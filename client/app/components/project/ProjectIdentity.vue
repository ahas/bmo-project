<template>
  <!-- The project's picture, name and description (`docs/design.md`, 「Who owns a project」). A file picked stands in the
       picture's place until it is saved or let go. -->
  <div class="flex flex-col gap-6">
    <section class="flex flex-col gap-3" aria-labelledby="project-picture">
      <h2 id="project-picture" class="text-sm font-medium text-highlighted">{{ $t("project.heading.picture") }}</h2>
      <div class="flex items-center gap-4">
        <UAvatar v-bind="shown" size="3xl" class="shrink-0" />
        <div class="flex min-w-0 flex-wrap gap-2">
          <template v-if="draft.picked.value === null">
            <UButton color="neutral" variant="outline" icon="i-material-symbols-add-photo-alternate-outline" :label="$t('project.action.choose_picture')" :disabled="busy !== null" @click="chooser?.click()" />
            <UButton v-if="props.project.pictureAt !== null" color="neutral" variant="ghost" icon="i-material-symbols-delete-outline" :label="$t('project.action.remove_picture')" :loading="busy === 'drop-picture'" :disabled="busy !== null" @click="dropPicture" />
          </template>
          <template v-else>
            <UButton icon="i-material-symbols-check" :label="$t('common.action.save')" :loading="busy === 'picture'" :disabled="busy !== null" @click="savePicture" />
            <UButton color="neutral" variant="ghost" :label="$t('common.action.cancel')" :disabled="busy !== null" @click="draft.letGo" />
          </template>
        </div>
        <input ref="chooser" type="file" accept="image/png,image/jpeg,image/gif,image/webp" hidden :aria-label="$t('project.action.choose_picture')" @change="pick" />
      </div>
    </section>

    <section class="flex flex-col gap-3" aria-labelledby="project-naming">
      <h2 id="project-naming" class="text-sm font-medium text-highlighted">{{ $t("project.heading.naming") }}</h2>
      <UFormField :label="$t('project.label.name')" required>
        <UInput v-model="draft.name.value" class="w-full" :maxlength="120" />
      </UFormField>
      <UFormField :label="$t('project.label.description')">
        <GrowingTextarea v-model="draft.description.value" class="w-full" :rows="2" :maxlength="1000" />
      </UFormField>
      <div class="flex justify-end">
        <UButton :label="$t('common.action.save')" :disabled="!draft.edited.value || draft.name.value.trim().length === 0" :loading="saving" @click="save" />
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, useTemplateRef } from "vue";
import { useI18n } from "vue-i18n";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";

import { useProject } from "../../composables/useProject";
import { projectFace } from "../../domain/pickers";

import type { IdentityDraft } from "../../composables/useIdentityDraft";
import type { Project } from "../../../shared/types";

const props = defineProps<{ project: Project; draft: IdentityDraft }>();

const emit = defineEmits<{ changed: [] }>();

const { t } = useI18n();
const { api, attempt } = useProject();

const saving = ref(false);
// The picture's act under way, whose button spins until it ends.
const busy = ref<"picture" | "drop-picture" | null>(null);

const chooser = useTemplateRef<HTMLInputElement>("chooser");
const shown = computed(() => (props.draft.picked.value === null ? projectFace(props.project) : { src: props.draft.picked.value.preview, alt: props.project.name }));
// The picture's refusals, said of a picture where the pack's words for the same codes speak of text.
const PICTURE_REFUSALS = { "bad-request": "project.message.not_a_picture", "too-large": "project.message.picture_too_large" };

function pick(event: Event): void {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  // Emptied, so the same file picked again is told of again.
  input.value = "";
  if (file !== undefined) props.draft.pick(file);
}

async function savePicture(): Promise<void> {
  const file = props.draft.picked.value?.file;
  if (file === undefined) return;
  busy.value = "picture";
  const saved = await attempt(() => api.setPicture(props.project.id, file), t("project.message.saved"), PICTURE_REFUSALS);
  busy.value = null;
  if (!saved) return;
  props.draft.letGo();
  emit("changed");
}

async function dropPicture(): Promise<void> {
  busy.value = "drop-picture";
  const dropped = await attempt(() => api.dropPicture(props.project.id), t("project.message.picture_removed"));
  busy.value = null;
  if (dropped) emit("changed");
}

async function save(): Promise<void> {
  saving.value = true;
  const write = async (): Promise<void> => {
    // The fields take what was saved, since the name is trimmed on the way.
    const saved = await api.change(props.project.id, { name: props.draft.name.value.trim(), description: props.draft.description.value });
    props.draft.saved(saved);
  };
  if (await attempt(write, t("project.message.saved"))) emit("changed");
  saving.value = false;
}
</script>
