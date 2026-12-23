<template>
  <!-- A job raised into the project's queue (`docs/api.md`, 「The TODO queue」): what it is to reach and what stands
       around it, the role it is for, the model where the reader has no worker of that role, the goal it belongs to
       where it was not raised from one, the repository it is worked in, offered from among that goal's own, and the
       pipeline it runs. -->
  <SettingsDialog v-model:open="open" :title="$t('project.title_job')" :dirty="changes">
    <UFormField :label="$t('project.label.title')" required>
      <UInput v-model="title" class="w-full" :maxlength="200" />
    </UFormField>
    <UFormField :label="$t('project.label.goal_job')" required>
      <GrowingTextarea v-model="goalText" class="w-full" :rows="3" />
    </UFormField>
    <UFormField :label="$t('project.label.background_job')">
      <GrowingTextarea v-model="background" class="w-full" :rows="3" />
    </UFormField>
    <div class="grid gap-4 sm:grid-cols-2">
      <UFormField :label="$t('project.label.role')" required>
        <ChoicePick v-model="role" kind="roles" :aria-label="$t('project.label.role')" />
      </UFormField>
      <UFormField :label="$t('project.label.model')" :help="$t('project.hint.model')" :ui="FIELD_HELP">
        <ChoicePick v-model="model" kind="models" :role="role" :aria-label="$t('project.label.model')" :empty="$t('project.message.no_models')" :none="$t('project.label.any_model')" />
      </UFormField>
    </div>
    <UFormField v-if="pipelineItems.length > 0" :label="$t('project.label.pipeline')">
      <ChoiceSelect v-model="pipeline" :items="pipelineItems" :ui="PICKER_LIST" value-key="value" class="w-full" />
    </UFormField>
    <UFormField v-if="props.goal === undefined && readGoals && goalItems.length > 1" :label="$t('project.label.goal')">
      <ChoiceSelect v-model="goal" :items="goalItems" :ui="PICKER_LIST" value-key="value" class="w-full" />
    </UFormField>
    <UFormField v-if="repositoryItems.length > 1" :label="$t('project.label.repository')">
      <ChoiceSelect v-model="repository" :items="repositoryItems" :ui="PICKER_LIST" value-key="value" class="w-full" />
    </UFormField>

    <template #footer>
      <UButton :label="$t('project.action.new_job')" :disabled="!savable" :loading="saving" @click="save" />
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

import type { Goal, OwnedPipelines, Project } from "../../../shared/types";

// `goal` is the goal the item is raised under, where the screen that opened this already stands for one: a goal's
// own view passes it, the goal-less pane passes nothing at all, and a screen that lists the whole queue leaves it out
// so the reader chooses here.
const props = withDefaults(defineProps<{ project: Project; issue?: string | null; goal?: Goal | null }>(), {
  issue: null,
  goal: undefined
});

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ raised: [] }>();

const { t } = useI18n();
const { api, failed } = useProject();

const NONE = "none";

const title = ref("");
const goalText = ref("");
const background = ref("");
const role = ref("coder");
const model = ref("");
const repository = ref(NONE);
const goal = ref(NONE);
// The default, sent as no pipeline at all.
const pipeline = ref("");
const pipelines = ref<OwnedPipelines | null>(null);
const repositories = ref<string[]>([]);
const goals = ref<Goal[]>([]);
const readGoals = ref(false);
const saving = ref(false);
const changes = useOpenedWith(
  () => ({ title: title.value, goalText: goalText.value, background: background.value, role: role.value, model: model.value, repository: repository.value, goal: goal.value, pipeline: pipeline.value }),
  { open }
);

const savable = computed(() => title.value.trim().length > 0 && goalText.value.trim().length > 0 && role.value.trim().length > 0);

// The goal the item will stand under: the one this was opened from, the one chosen here, or none.
const under = computed<Goal | null>(() =>
  props.goal !== undefined ? props.goal : goals.value.find((one) => one.id === goal.value) ?? null
);

// A goal that concerns repositories of its own works in those alone; one that chose none takes any of the project's.
const offered = computed(() => {
  const chosen = under.value?.repositories ?? [];
  return chosen.length === 0 ? repositories.value : repositories.value.filter((one) => chosen.includes(one));
});

const repositoryItems = computed(() => [
  { label: t("project.label.no_repository"), value: NONE },
  ...offered.value.map((value) => ({ label: value, value }))
]);
const goalItems = computed(() => [
  { label: t("project.label.no_goal"), value: NONE },
  ...goals.value.filter((one) => one.state !== "done").map((one) => ({ label: one.title, value: one.id }))
]);

// The project's own apart from the shared ones; none where bmo-pipeline is not installed or did not answer.
const pipelineItems = computed(() => {
  if (pipelines.value === null) return [];
  const group = (heading: string, list: { name: string }[]) =>
    list.length === 0 ? [] : [[{ type: "label" as const, label: heading }, ...list.map((one) => ({ label: one.name, value: one.name }))]];
  return [
    [{ label: t("project.label.default_choice"), value: "" }],
    ...group(t("project.label.group_project"), pipelines.value.pipelines),
    ...group(t("project.label.shared"), pipelines.value.shared)
  ];
});

watch(role, () => {
  model.value = "";
});

// The repository chosen may fall outside the goal the item is moved to while the form is open; the choice is then
// taken back so the service is never asked for a filing it would refuse.
watch(under, () => {
  if (repository.value !== NONE && !offered.value.includes(repository.value)) repository.value = NONE;
});

watch(open, async (now) => {
  if (!now) return;
  title.value = "";
  goalText.value = "";
  background.value = "";
  model.value = "";
  repository.value = NONE;
  goal.value = NONE;
  pipeline.value = "";
  if (props.project.offers.pipelines) {
    void api
      .pipelines(props.project.id)
      .then((listed) => (pipelines.value = listed))
      .catch(failed);
  }
  try {
    repositories.value = (await api.repositories(props.project.id)).items.map((included) => included.repository);
    if (props.goal === undefined) {
      goals.value = (await api.goals(props.project.id)).items;
      readGoals.value = true;
    }
  } catch (error) {
    failed(error);
  }
});

async function save(): Promise<void> {
  saving.value = true;
  const held = under.value;
  try {
    await api.raiseTodo(props.project.id, {
      ...(props.issue !== null ? { issue: props.issue } : {}),
      title: title.value.trim(),
      goalText: goalText.value,
      ...(background.value.trim() ? { background: background.value } : {}),
      role: role.value.trim(),
      ...(model.value.trim() ? { model: model.value.trim() } : {}),
      ...(repository.value !== NONE ? { repository: repository.value } : {}),
      ...(held !== null ? { goal: held.id } : {}),
      ...(pipeline.value !== "" ? { pipeline: pipeline.value } : {})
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
