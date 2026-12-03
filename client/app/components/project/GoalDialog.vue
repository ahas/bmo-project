<template>
  <!-- A goal set or changed (`docs/api.md`, 「Goals」): what it is, why it stands, when it is due, and which of the
       project's repositories it concerns. Its state is not part of it: that is set on the goal itself. -->
  <SettingsDialog v-model:open="open" :title="$t(props.goal === null ? 'project.action.new_goal' : 'project.action.edit')" :dirty="changes">
    <UFormField :label="$t('project.label.title')" required>
      <UInput v-model="title" class="w-full" :maxlength="200" />
    </UFormField>
    <UFormField :label="$t('project.label.goal_why')">
      <GrowingTextarea v-model="why" class="w-full" :rows="2" />
    </UFormField>
    <UFormField :label="$t('project.label.due')" :help="$t('project.hint.due')" :ui="FIELD_HELP">
      <UInput v-model="due" type="date" class="w-full" :aria-label="$t('project.label.due')" />
    </UFormField>
    <UFormField :label="$t('project.label.goal_repositories')" :help="$t('project.hint.goal_repositories')" :ui="FIELD_HELP">
      <div v-if="!read" class="flex flex-col gap-2 py-2">
        <SkeletonBar class="h-5 w-1/3" />
        <SkeletonBar class="h-5 w-1/4" />
      </div>
      <p v-else-if="held.length === 0" class="py-2 text-center text-sm text-muted" :class="PROSE">{{ $t("project.message.no_repositories") }}</p>
      <div v-else class="flex flex-col gap-1 py-2">
        <UCheckbox v-for="repository in held" :key="repository" v-model="chosen" :value="repository" :label="repository" />
      </div>
    </UFormField>

    <template #footer>
      <UButton :label="$t(props.goal === null ? 'project.action.new_goal' : 'common.action.save')" :disabled="!savable" :loading="saving" @click="save" />
    </template>
  </SettingsDialog>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SettingsDialog from "bmo-ui/app/components/SettingsDialog.vue";
import { useOpenedWith } from "bmo-ui/app/domain/form-save";

import { useProject } from "../../composables/useProject";
import { FIELD_HELP, PROSE } from "../../domain/prose";

import type { Goal } from "../../../shared/types";

const props = withDefaults(defineProps<{ project: string; goal?: Goal | null }>(), { goal: null });

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ saved: [goal: Goal] }>();

const { t } = useI18n();
const { api, failed } = useProject();

const title = ref("");
const why = ref("");
const due = ref("");
const chosen = ref<string[]>([]);
const held = ref<string[]>([]);
const read = ref(false);
const saving = ref(false);

const changes = useOpenedWith(
  () => ({ title: title.value, why: why.value, due: due.value, chosen: [...chosen.value].sort().join(",") }),
  { open }
);

// The save stands only while the form holds something the record does not already have, and a title to save with.
const savable = computed(() => title.value.trim().length > 0 && changes.dirty.value);

// The due day is kept as the moment the project's own day begins, so a goal due today reads as due today wherever
// its members stand.
function momentOf(day: string): number | undefined {
  if (day === "") return undefined;
  const made = new Date(`${day}T00:00:00`).getTime();
  return Number.isNaN(made) ? undefined : made;
}

function dayOf(moment: number | null): string {
  if (moment === null) return "";
  const day = new Date(moment);
  const month = `${day.getMonth() + 1}`.padStart(2, "0");
  const date = `${day.getDate()}`.padStart(2, "0");
  return `${day.getFullYear()}-${month}-${date}`;
}

watch(open, async (now) => {
  if (!now) return;
  title.value = props.goal?.title ?? "";
  why.value = props.goal?.why ?? "";
  due.value = dayOf(props.goal?.dueAt ?? null);
  chosen.value = [...(props.goal?.repositories ?? [])];
  try {
    held.value = (await api.repositories(props.project)).items.map((included) => included.repository);
    read.value = true;
  } catch (error) {
    failed(error);
  }
});

async function save(): Promise<void> {
  saving.value = true;
  const body = {
    title: title.value.trim(),
    why: why.value.trim(),
    dueAt: momentOf(due.value),
    // An empty choice is the goal's own: it then concerns every repository of the project.
    repositories: chosen.value
  };
  try {
    const saved =
      props.goal === null
        ? await api.setGoal(props.project, body)
        : await api.changeGoal(props.project, props.goal.id, {
            title: body.title,
            why: body.why,
            dueAt: body.dueAt ?? null,
            repositories: body.repositories
          });
    open.value = false;
    emit("saved", saved);
  } catch (error) {
    failed(error);
  } finally {
    saving.value = false;
  }
}
</script>
