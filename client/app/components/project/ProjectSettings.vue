<template>
  <!-- The project's own settings (`docs/design.md`, 「Who owns a project」, 「Keeping them in step」): its picture, its
       name and description, handing it over, and archiving, restoring and deleting it. -->
  <div class="flex flex-col gap-6 p-4 pb-(--bmo-create-room)">
    <!-- A file picked stands in the picture's place until it is saved or let go. -->
    <section v-if="managing" class="flex flex-col gap-3" aria-labelledby="project-picture">
      <h2 id="project-picture" class="font-medium text-highlighted">{{ $t("project.heading.picture") }}</h2>
      <div class="flex items-center gap-4">
        <UAvatar v-bind="shown" size="3xl" class="shrink-0" />
        <div class="flex min-w-0 flex-wrap gap-2">
          <template v-if="picked === null">
            <UButton color="neutral" variant="outline" icon="i-material-symbols-add-photo-alternate-outline" :label="$t('project.action.choose_picture')" :disabled="busy !== null" @click="chooser?.click()" />
            <UButton v-if="props.project.pictureAt !== null" color="neutral" variant="ghost" icon="i-material-symbols-delete-outline" :label="$t('project.action.remove_picture')" :loading="busy === 'drop-picture'" :disabled="busy !== null" @click="dropPicture" />
          </template>
          <template v-else>
            <UButton icon="i-material-symbols-check" :label="$t('common.action.save')" :loading="busy === 'picture'" :disabled="busy !== null" @click="savePicture" />
            <UButton color="neutral" variant="ghost" :label="$t('common.action.cancel')" :disabled="busy !== null" @click="letGo" />
          </template>
        </div>
        <input ref="chooser" type="file" accept="image/png,image/jpeg,image/gif,image/webp" hidden :aria-label="$t('project.action.choose_picture')" @change="pick" />
      </div>
    </section>

    <section v-if="managing" class="flex flex-col gap-3" aria-labelledby="project-naming">
      <h2 id="project-naming" class="font-medium text-highlighted">{{ $t("project.heading.naming") }}</h2>
      <UFormField :label="$t('project.label.name')" required>
        <UInput v-model="name" class="w-full" :maxlength="120" />
      </UFormField>
      <UFormField :label="$t('project.label.description')">
        <GrowingTextarea v-model="description" class="w-full" :rows="2" :maxlength="1000" />
      </UFormField>
      <div class="flex justify-end">
        <UButton :label="$t('common.action.save')" :disabled="!changed || name.trim().length === 0" :loading="saving" @click="save" />
      </div>
    </section>

    <section v-if="handing" class="flex flex-col gap-2" aria-labelledby="project-handover">
      <h2 id="project-handover" class="font-medium text-highlighted">{{ $t("project.heading.handover") }}</h2>
      <form class="flex gap-2" @submit.prevent="handover">
        <div class="min-w-0 flex-1">
          <ChoicePick v-model="heir" kind="people" :empty="$t('project.message.no_people')" :placeholder="$t('project.placeholder.account')" :aria-label="$t('project.placeholder.account')" />
        </div>
        <UButton type="submit" color="neutral" variant="outline" :label="$t('project.action.handover')" :disabled="heir === ''" :loading="busy === 'handover'" />
      </form>
    </section>

    <section v-if="managing || restorable || props.project.access === 'owner'" class="flex flex-col gap-2" aria-labelledby="project-keeping">
      <h2 id="project-keeping" class="font-medium text-highlighted">{{ $t("project.heading.keeping") }}</h2>
      <div class="flex flex-wrap gap-2">
        <UButton v-if="managing" color="neutral" variant="outline" icon="i-material-symbols-inventory-2-outline" :label="$t('project.action.archive')" :loading="busy === 'archive'" @click="archive" />
        <UButton v-if="restorable" color="neutral" variant="outline" icon="i-material-symbols-unarchive-outline" :label="$t('project.action.restore')" :loading="busy === 'restore'" @click="restore" />
        <UButton v-if="props.project.access === 'owner'" color="error" variant="outline" icon="i-material-symbols-delete-outline" :label="$t('project.action.delete')" :loading="busy === 'delete'" @click="remove" />
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, ref, useTemplateRef } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter } from "vue-router";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { reaches, useProject } from "../../composables/useProject";
import { projectFace } from "../../domain/pickers";
import ChoicePick from "./ChoicePick.vue";

import type { Project } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

const emit = defineEmits<{ changed: [] }>();

const { t } = useI18n();
const { api, attempt } = useProject();
const router = useRouter();

const name = ref(props.project.name);
const description = ref(props.project.description);
const saving = ref(false);
// The act under way, whose button spins until it ends.
const busy = ref<string | null>(null);

async function busied(name: string, run: () => Promise<boolean>): Promise<boolean> {
  busy.value = name;
  try {
    return await run();
  } finally {
    busy.value = null;
  }
}

const managing = computed(() => props.project.archivedAt === null && reaches(props.project.access, "manage"));
const restorable = computed(() => props.project.archivedAt !== null && reaches(props.project.access, "manage"));
const heir = ref("");
const handing = computed(() => props.project.archivedAt === null && props.project.access === "owner" && props.project.owner.kind === "person");
const changed = computed(() => name.value !== props.project.name || description.value !== props.project.description);

const chooser = useTemplateRef<HTMLInputElement>("chooser");
const picked = ref<{ file: File; preview: string } | null>(null);
const shown = computed(() => (picked.value === null ? projectFace(props.project) : { src: picked.value.preview, alt: props.project.name }));
// The picture's refusals, said of a picture where the pack's words for the same codes speak of text.
const PICTURE_REFUSALS = { "bad-request": "project.message.not_a_picture", "too-large": "project.message.picture_too_large" };

function letGo(): void {
  if (picked.value !== null) URL.revokeObjectURL(picked.value.preview);
  picked.value = null;
}

function pick(event: Event): void {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  // Emptied, so the same file picked again is told of again.
  input.value = "";
  if (file === undefined) return;
  letGo();
  picked.value = { file, preview: URL.createObjectURL(file) };
}

async function savePicture(): Promise<void> {
  const file = picked.value?.file;
  if (file === undefined) return;
  if (!(await busied("picture", () => attempt(() => api.setPicture(props.project.id, file), t("project.message.saved"), PICTURE_REFUSALS)))) return;
  letGo();
  emit("changed");
}

async function dropPicture(): Promise<void> {
  if (await busied("drop-picture", () => attempt(() => api.dropPicture(props.project.id), t("project.message.picture_removed")))) emit("changed");
}

onBeforeUnmount(letGo);

async function save(): Promise<void> {
  saving.value = true;
  if (await attempt(() => api.change(props.project.id, { name: name.value.trim(), description: description.value }), t("project.message.saved"))) emit("changed");
  saving.value = false;
}

async function handover(): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.handover"), item: heir.value.trim(), confirm: t("project.action.handover") }))) return;
  if (await busied("handover", () => attempt(() => api.handover(props.project.id, heir.value.trim())))) emit("changed");
}

async function archive(): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.archive"), item: props.project.name, effect: t("project.question.archive_effect"), confirm: t("project.action.archive") }))) return;
  if (await busied("archive", () => attempt(() => api.archive(props.project.id)))) emit("changed");
}

async function restore(): Promise<void> {
  if (await busied("restore", () => attempt(() => api.restore(props.project.id)))) emit("changed");
}

async function remove(): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.delete"), item: props.project.name, effect: t("project.question.delete_effect"), confirm: t("project.action.delete") }))) return;
  if (await busied("delete", () => attempt(() => api.remove(props.project.id)))) await router.push("/project");
}
</script>
