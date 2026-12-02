<template>
  <!-- The project's own settings (`docs/design.md`, 「Who owns a project」, 「Keeping them in step」): its name and
       description, the reader's own supervisor in its room, and archiving, restoring and deleting it. -->
  <div class="flex flex-col gap-6 p-4 pb-(--bmo-create-room)">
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

    <section class="flex flex-col gap-2" aria-labelledby="project-room">
      <h2 id="project-room" class="font-medium text-highlighted">{{ $t("project.heading.room") }}</h2>
      <p class="text-sm text-muted" :class="PROSE">{{ $t("project.message.designate_explained") }}</p>
      <p v-if="props.project.standing.room === 'pending'" class="text-sm text-muted" :class="PROSE">{{ $t("project.message.room_pending") }}</p>
      <div>
        <UButton color="neutral" variant="outline" icon="i-material-symbols-smart-toy-outline" :label="$t('project.action.designate')" :loading="busy === 'designate'" :disabled="props.project.room === null || props.project.archivedAt !== null" @click="designate" />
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
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter } from "vue-router";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { reaches, useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";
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

async function save(): Promise<void> {
  saving.value = true;
  if (await attempt(() => api.change(props.project.id, { name: name.value.trim(), description: description.value }), t("project.message.saved"))) emit("changed");
  saving.value = false;
}

async function handover(): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.handover"), item: heir.value.trim(), confirm: t("project.action.handover") }))) return;
  if (await busied("handover", () => attempt(() => api.handover(props.project.id, heir.value.trim())))) emit("changed");
}

async function designate(): Promise<void> {
  await busied("designate", () => attempt(() => api.designate(props.project.id), t("project.message.designated")));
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
