<template>
  <!-- The project's queue with its goals as headings (`docs/design.md`, 「Goals」, 「The console surface」): the
       console's job queue panel, handed the queue, the goals and what a member may do to them. It waits for the goals,
       so no item stands under no goal while they are read. -->
  <div class="flex min-h-0 flex-1 flex-col">
    <div v-if="goals === null && failure" class="flex flex-col items-center gap-3 px-4 py-10 text-center">
      <p class="text-sm text-muted" :class="PROSE">{{ $t("project.message.failed") }}</p>
      <UButton color="neutral" variant="outline" icon="i-material-symbols-refresh" :label="$t('common.action.refresh')" @click="load" />
    </div>
    <div v-else-if="goals === null" class="p-4">
      <ContentSkeleton :rows="3" list-class="flex flex-col gap-2" :label="$t('project.status.loading')">
        <SkeletonLine width="w-56" />
      </ContentSkeleton>
    </div>
    <component
      :is="props.panel.component"
      v-else
      :queue="props.project.queue"
      :groups="groups"
      :ungrouped="$t('project.label.no_goal')"
      :actions="actions"
      :row-menu="editable ? rowMenu : undefined"
      :reveal="reveal"
      :on-revealed="revealed"
      :on-changed="load"
    />

    <GoalDialog v-model:open="editing" :project="props.project.id" :goal="edited" @saved="afterSave" />
    <TodoDialog v-model:open="raising" :project="props.project" :goal="raisedUnder" @raised="load" />
    <MoveGoalDialog v-model:open="moving" :goals="goals ?? []" :standing="movedItem?.group ?? null" @move="move" />
  </div>
</template>

<script setup lang="ts">
import { computed, onActivated, onDeactivated, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";
import { countText } from "bmo-ui/app/domain/numbers";
import { askQuestion } from "bmo-ui/app/domain/question";
import { Refusal } from "bmo-ui/app/domain/relay-failure";

import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { goalGroups, itemsLeft } from "../../domain/goal-groups";
import { PROSE } from "../../domain/prose";
import GoalDialog from "./GoalDialog.vue";
import MoveGoalDialog from "./MoveGoalDialog.vue";
import TodoDialog from "./TodoDialog.vue";

import type { LentAction, LentRow, TodoPanelOffer } from "../../composables/useTodoPanel";
import type { Goal, GoalState, Project } from "../../../shared/types";

const props = defineProps<{
  project: Project;
  panel: TodoPanelOffer;
  /** Bumped on each read of the project after a change, on which the goals are read again. */
  stamp: number;
  /** The goal an address asked to see, until it has been shown. */
  asked?: string | null | undefined;
  onAsked?: (() => void) | undefined;
}>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const goals = ref<Goal[] | null>(null);
const failure = ref(false);
const editing = ref(false);
const edited = ref<Goal | null>(null);
const raising = ref(false);
const raisedUnder = ref<Goal | undefined>(undefined);
const moving = ref(false);
const movedItem = ref<LentRow | null>(null);
// A goal just saved, shown as one an address asked for is.
const saved = ref<string | null>(null);

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));
const reveal = computed(() => saved.value ?? props.asked ?? null);

const groups = computed(() =>
  goalGroups(goals.value ?? [], {
    t: (key, named) => (named === undefined ? t(key) : t(key, named)),
    now: Date.now(),
    acts: editable.value ? { raise, edit: openEditor, setState, remove } : null
  })
);

const actions = computed<LentAction[]>(() =>
  editable.value
    ? [
        { label: t("project.action.new_goal"), icon: "i-material-symbols-flag-outline", onSelect: () => openEditor(null) },
        { label: t("project.action.new_job"), icon: "i-material-symbols-add", onSelect: () => raise(undefined) }
      ]
    : []
);

function rowMenu(item: LentRow): LentAction[] {
  return [
    {
      label: t("project.action.move_goal"),
      icon: "i-material-symbols-drive-file-move-outline",
      onSelect: () => {
        movedItem.value = item;
        moving.value = true;
      }
    }
  ];
}

function revealed(): void {
  if (saved.value !== null) saved.value = null;
  else props.onAsked?.();
}

async function load(): Promise<boolean> {
  failure.value = false;
  try {
    goals.value = (await api.goals(props.project.id)).items;
    return true;
  } catch (error) {
    failure.value = true;
    failed(error);
    return false;
  }
}

const held = (id: string): boolean => goals.value?.some((goal) => goal.id === id) ?? false;

// The panel passes over a heading it was not handed, so a goal the project does not hold is let go of here, once a
// fresh read says so: the list standing may be older than the goal asked for.
watch(
  reveal,
  async (wanted) => {
    if (wanted === null || held(wanted)) return;
    if ((await load()) && reveal.value === wanted && !held(wanted)) revealed();
  },
  { immediate: true }
);

function openEditor(goal: Goal | null): void {
  edited.value = goal;
  editing.value = true;
}

function raise(goal: Goal | undefined): void {
  raisedUnder.value = goal;
  raising.value = true;
}

async function afterSave(goal: Goal): Promise<void> {
  await load();
  saved.value = goal.id;
}

// A goal's state is a word about the outcome, never a count of its items: setting it done while items still stand
// says how many stand, and asks.
async function setState(goal: Goal, state: GoalState): Promise<void> {
  const left = itemsLeft(goal);
  if (
    state === "done" &&
    left > 0 &&
    !(await askQuestion({
      title: t("project.question.finish_goal"),
      item: goal.title,
      effect: t("project.message.goal_left", { n: countText(left) }),
      confirm: t("project.action.set_state", { state: t("project.goal_state.done") })
    }))
  )
    return;
  if (await attempt(() => api.changeGoal(props.project.id, goal.id, { state }))) await load();
}

async function remove(goal: Goal): Promise<void> {
  const left = itemsLeft(goal);
  const effect = t("project.question.remove_goal_effect");
  if (
    !(await askQuestion({
      title: t("project.question.remove_goal"),
      item: goal.title,
      effect: left > 0 ? `${effect} · ${t("project.message.goal_left", { n: countText(left) })}` : effect,
      confirm: t("project.action.delete")
    }))
  )
    return;
  if (await attempt(() => api.removeGoal(props.project.id, goal.id), t("project.message.goal_removed"))) await load();
}

async function move(goal: string | null): Promise<void> {
  const item = movedItem.value;
  if (item === null) return;
  const moved = await attempt(async () => {
    const [refused] = (await api.moveTodos(props.project.id, [String(item.id)], goal)).refused;
    if (refused) throw new Refusal(409, refused.code, refused.error);
  });
  if (moved) await load();
}

let left = false;
onDeactivated(() => (left = true));
onActivated(() => {
  if (!left) return;
  left = false;
  void load();
});
watch(() => props.stamp, load);
onMounted(load);
</script>
