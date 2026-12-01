<template>
  <!-- A project made (`docs/api.md`, 「Projects」): its name, a few lines saying what it is for, and the unit that owns
       it where it is a unit's; a person's own where none is named. -->
  <SettingsDialog v-model:open="open" :title="$t('project.title_new')" :dirty="name.length > 0">
    <UFormField :label="$t('project.label.name')" required>
      <UInput v-model="name" class="w-full" :maxlength="120" autofocus />
    </UFormField>

    <UFormField :label="$t('project.label.description')">
      <GrowingTextarea v-model="description" class="w-full" :rows="2" :maxlength="1000" />
    </UFormField>

    <UFormField :label="$t('project.label.unit')">
      <UInput v-model="unit" class="w-full" inputmode="numeric" />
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

import { useProject } from "../../composables/useProject";

import type { Project } from "../../../shared/types";

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ made: [project: Project] }>();

const { api, failed } = useProject();

const name = ref("");
const description = ref("");
const unit = ref("");
const saving = ref(false);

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
