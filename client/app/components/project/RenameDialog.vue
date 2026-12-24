<template>
  <!-- A project's name changed from its row in the list (`docs/api.md`, 「Projects」). -->
  <SettingsDialog v-model:open="open" :title="$t('project.action.rename')" :dirty="changes">
    <UFormField :label="$t('project.label.name')" required>
      <UInput v-model="name" class="w-full" :maxlength="120" autofocus @keydown.enter="submit" />
    </UFormField>

    <template #footer>
      <UButton :label="$t('common.action.save')" :disabled="!savable" :loading="saving" @click="save" />
    </template>
  </SettingsDialog>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import SettingsDialog from "bmo-ui/app/components/SettingsDialog.vue";
import { useOpenedWith } from "bmo-ui/app/domain/form-save";

import { useProject } from "../../composables/useProject";

import type { Project } from "../../../shared/types";

const open = defineModel<boolean>("open", { default: false });

const props = defineProps<{ project: Project | null }>();

const emit = defineEmits<{ renamed: [project: Project] }>();

const { api, failed } = useProject();

const name = ref("");
const saving = ref(false);
const savable = computed(() => name.value.trim().length > 0);
// Whether the form holds a change from what it opened with, which closing it asks about.
const changes = useOpenedWith(() => ({ name: name.value }), { open });

watch(open, (now) => {
  if (now) name.value = props.project?.name ?? "";
});

// The Enter that ends a composed syllable is the input method's, not a save.
function submit(event: KeyboardEvent): void {
  if (!event.isComposing && savable.value && !saving.value) void save();
}

async function save(): Promise<void> {
  if (props.project === null) return;
  saving.value = true;
  try {
    const renamed = await api.change(props.project.id, { name: name.value.trim() });
    open.value = false;
    emit("renamed", renamed);
  } catch (error) {
    failed(error);
  } finally {
    saving.value = false;
  }
}
</script>
