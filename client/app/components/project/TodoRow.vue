<template>
  <!-- One TODO item of the project's queue (`docs/design.md`, 「What a project carries」): its state as a mark, its
       title as the line that takes what room is left, and what is done to it at the trailing end. The project's TODO
       view and the goal it belongs to both stand their rows on this one shape, and both move it, hold it, release it
       and drop it the same way. -->
  <li class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2">
    <UTooltip :text="stateWord(todo.state)">
      <UIcon :name="stateIcon(todo.state)" class="size-5 shrink-0 text-muted" :class="todo.state === 'leased' ? 'animate-spin' : ''" :aria-label="stateWord(todo.state)" role="img" />
    </UTooltip>
    <span class="min-w-0 flex-1 truncate text-highlighted">{{ todo.title }}</span>
    <template v-if="props.editable && !ended">
      <UDropdownMenu v-if="props.goals !== null" :items="moves">
        <IconButton :label="$t('project.action.move_goal')" icon="i-material-symbols-drive-file-move-outline" />
      </UDropdownMenu>
      <IconButton v-if="todo.state === 'held'" :label="$t('project.action.release')" icon="i-material-symbols-play-arrow-outline" :loading="busy === 'held'" @click="hold(false)" />
      <IconButton v-else :label="$t('project.action.hold')" icon="i-material-symbols-pause-outline" :loading="busy === 'held'" @click="hold(true)" />
      <IconButton :label="$t('project.action.drop')" icon="i-material-symbols-close" :loading="busy === 'drop'" @click="drop" />
    </template>
  </li>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useProject } from "../../composables/useProject";

import type { Goal, Todo } from "../../../shared/types";

const props = defineProps<{ project: string; todo: Todo; editable: boolean; goals: Goal[] | null }>();

const emit = defineEmits<{ changed: [] }>();

const { t, te } = useI18n();
const { api, attempt } = useProject();

const busy = ref<string | null>(null);

const STATE_ICONS: Record<string, string> = {
  draft: "i-material-symbols-edit-note-outline",
  open: "i-material-symbols-schedule-outline",
  leased: "i-material-symbols-progress-activity",
  held: "i-material-symbols-pause-circle-outline",
  done: "i-material-symbols-check-circle-outline",
  dropped: "i-material-symbols-cancel-outline",
  merged: "i-material-symbols-merge"
};

function stateIcon(state: string): string {
  return STATE_ICONS[state] ?? "i-material-symbols-radio-button-unchecked";
}

function stateWord(state: string): string {
  return te(`project.todo_state.${state}`) ? t(`project.todo_state.${state}`) : state;
}

const ended = computed(() => ["done", "dropped", "merged"].includes(props.todo.state));

// Every goal of the project it could go to, and the row of no goal for taking it off all of them. The goal it stands under
// is marked, so the menu says where the item is before it says where it would go.
const moves = computed(() => [
  { label: t("project.label.goal"), type: "label" as const },
  ...(props.goals ?? []).map((goal) => ({
    label: goal.title,
    icon: standing.value === goal.id ? "i-material-symbols-check" : undefined,
    onSelect: () => moveTo(goal.id)
  })),
  { type: "separator" as const },
  {
    label: t("project.label.no_goal"),
    icon: standing.value === null ? "i-material-symbols-check" : undefined,
    onSelect: () => moveTo(null)
  }
]);

const standing = computed<string | null>(() => props.todo.labels?.goal ?? null);

async function moveTo(goal: string | null): Promise<void> {
  if (await attempt(() => api.moveTodo(props.project, props.todo.id, goal), t("project.message.todo_moved"))) emit("changed");
}

async function hold(held: boolean): Promise<void> {
  busy.value = "held";
  if (await attempt(() => api.holdTodo(props.project, props.todo.id, held))) emit("changed");
  busy.value = null;
}

async function drop(): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.drop_todo"), item: props.todo.title, confirm: t("project.action.drop") }))) return;
  busy.value = "drop";
  if (await attempt(() => api.closeTodo(props.project, props.todo.id, t("project.message.dropped_reason")))) emit("changed");
  busy.value = null;
}
</script>
