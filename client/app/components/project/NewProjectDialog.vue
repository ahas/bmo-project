<template>
  <!-- A project made (`docs/api.md`, 「Projects」): its name, a few lines saying what it is for, and the unit that owns
       it where it is a unit's; a person's own where none is named. -->
  <SettingsDialog v-model:open="open" :title="$t('project.title_new')" :dirty="changes">
    <UFormField :label="$t('project.label.name')" required>
      <UInput v-model="name" class="w-full" :maxlength="120" autofocus />
    </UFormField>

    <UFormField :label="$t('project.label.description')">
      <GrowingTextarea v-model="description" class="w-full" :rows="2" :maxlength="1000" />
    </UFormField>

    <UFormField :label="$t('project.label.unit')" :help="$t('project.hint.unit')" :ui="FIELD_HELP">
      <ChoicePick v-model="unit" kind="units" :aria-label="$t('project.label.unit')" :placeholder="$t('project.placeholder.own_project')" :none="$t('project.placeholder.own_project')" />
    </UFormField>

    <template #footer>
      <UButton :label="$t('project.action.make')" :disabled="name.trim().length === 0" :loading="saving" @click="save" />
    </template>
  </SettingsDialog>
</template>

<script setup lang="ts">
import { ref, watch } from "vue";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";
import SettingsDialog from "bmo-ui/app/components/SettingsDialog.vue";
import { useOpenedWith } from "bmo-ui/app/domain/form-save";

import { useProject } from "../../composables/useProject";
import { FIELD_HELP } from "../../domain/prose";
import ChoicePick from "./ChoicePick.vue";

import type { Project } from "../../../shared/types";

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ made: [project: Project] }>();

const { api, failed } = useProject();

const name = ref("");
const description = ref("");
const unit = ref("");
const saving = ref(false);
// Whether the form holds a change from what it opened with, which closing it asks about.
const changes = useOpenedWith(() => ({ name: name.value, description: description.value, unit: unit.value }), { open });

watch(open, (now) => {
  if (now) {
    name.value = "";
    description.value = "";
    unit.value = "";
  }
});

async function save(): Promise<void> {
  saving.value = true;
  try {
    const made = await api.create({ name: name.value.trim(), description: description.value, ...(unit.value.trim() ? { unit: unit.value.trim() } : {}) });
    open.value = false;
    emit("made", made);
  } catch (error) {
    failed(error);
  } finally {
    saving.value = false;
  }
}
</script>
