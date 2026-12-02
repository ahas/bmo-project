<template>
  <!-- A TODO item raised into the project's queue (`docs/api.md`, 「The TODO queue」): what the work is, the role it is
       for, the model where the reader has no worker of that role, and the project's repository it is worked in. -->
  <SettingsDialog v-model:open="open" :title="$t('project.title_todo')" :dirty="changes">
    <UFormField :label="$t('project.label.title')" required>
      <UInput v-model="title" class="w-full" :maxlength="200" />
    </UFormField>
    <UFormField :label="$t('project.label.brief')" required>
      <GrowingTextarea v-model="brief" class="w-full" :rows="3" />
    </UFormField>
    <div class="grid gap-4 sm:grid-cols-2">
      <UFormField :label="$t('project.label.role')" required>
        <ChoicePick v-model="role" kind="roles" :aria-label="$t('project.label.role')" />
      </UFormField>
      <UFormField :label="$t('project.label.model')" :help="$t('project.hint.model')" :ui="FIELD_HELP">
        <ChoicePick v-model="model" kind="models" :role="role" :aria-label="$t('project.label.model')" :empty="$t('project.message.no_models')" :none="$t('project.label.any_model')" />
      </UFormField>
    </div>
    <UFormField v-if="repositoryItems.length > 1" :label="$t('project.label.repository')">
      <ChoiceSelect v-model="repository" :items="repositoryItems" :ui="PICKER_LIST" value-key="value" class="w-full" />
    </UFormField>

    <template #footer>
      <UButton :label="$t('project.action.new_todo')" :disabled="!savable" :loading="saving" @click="save" />
    </template>
  </SettingsDialog>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";
import SettingsDialog from "bmo-ui/app/components/SettingsDialog.vue";
import { useOpenedWith } from "bmo-ui/app/domain/form-save";

import { useProject } from "../../composables/useProject";
import { PICKER_LIST } from "../../domain/pickers";
import { FIELD_HELP } from "../../domain/prose";
import ChoicePick from "./ChoicePick.vue";

import type { Project } from "../../../shared/types";

const props = withDefaults(defineProps<{ project: Project; issue?: string | null }>(), { issue: null });

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ raised: [] }>();

const { t } = useI18n();
const { api, failed } = useProject();

const NONE = "none";

const title = ref("");
const brief = ref("");
const role = ref("coder");
const model = ref("");
const repository = ref(NONE);
const repositories = ref<string[]>([]);
const saving = ref(false);
const changes = useOpenedWith(
  () => ({ title: title.value, brief: brief.value, role: role.value, model: model.value, repository: repository.value }),
  { open }
);

const savable = computed(() => title.value.trim().length > 0 && brief.value.trim().length > 0 && role.value.trim().length > 0);
const repositoryItems = computed(() => [{ label: t("project.label.no_repository"), value: NONE }, ...repositories.value.map((value) => ({ label: value, value }))]);

watch(role, () => {
  model.value = "";
});

watch(open, async (now) => {
  if (!now) return;
  title.value = "";
  brief.value = "";
  model.value = "";
  repository.value = NONE;
  try {
    repositories.value = (await api.repositories(props.project.id)).items.map((included) => included.repository);
  } catch (error) {
    failed(error);
  }
});

async function save(): Promise<void> {
  saving.value = true;
  try {
    await api.raiseTodo(props.project.id, {
      ...(props.issue !== null ? { issue: props.issue } : {}),
      title: title.value.trim(),
      brief: brief.value,
      role: role.value.trim(),
      ...(model.value.trim() ? { model: model.value.trim() } : {}),
      ...(repository.value !== NONE ? { repository: repository.value } : {})
    });
    open.value = false;
    emit("raised");
  } catch (error) {
    failed(error);
  } finally {
    saving.value = false;
  }
}
</script>
