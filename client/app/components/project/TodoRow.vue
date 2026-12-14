<template>
  <!-- One TODO item of the project's queue (`docs/design.md`, 「What a project carries」): its state as a mark, its
       number and title as the line that takes what room is left, its tags on a line of their own, and at the trailing
       end the keys that tag it, move it between goals, hold it, release it and drop it. -->
  <li class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2">
    <HintTip class="inline-flex shrink-0" :text="stateWord(todo.state)" role="img" :aria-label="stateWord(todo.state)">
      <UIcon :name="stateIcon(todo.state)" class="size-5 text-muted" :class="todo.state === 'leased' ? 'animate-spin' : ''" />
    </HintTip>
    <span class="flex min-w-0 flex-1 flex-col items-start gap-1">
      <SearchText class="w-full truncate text-sm text-highlighted" :text="`#${todo.id} ${todo.title}`" :query="query" />
      <span v-if="carried.length" class="flex max-w-full flex-wrap gap-1">
        <TagChip v-for="tag in carried" :key="tag.id" :tag="tag" :query="query" />
      </span>
    </span>
    <span v-if="props.editable" class="flex shrink-0 items-center">
      <TagPick v-if="tags.length" :tags="tags" :chosen="carried.map((tag) => tag.id)" :busy="busy === 'tags'" @pick="pick" />
      <template v-if="!ended">
        <GoalMove v-if="props.goals !== null" :goals="props.goals" :standing="todo.labels?.goal ?? null" @move="moveTo" />
        <IconButton v-if="todo.state === 'held'" :label="$t('project.action.release')" icon="i-material-symbols-play-arrow-outline" :loading="busy === 'held'" @click="hold(false)" />
        <IconButton v-else :label="$t('project.action.hold')" icon="i-material-symbols-pause-outline" :loading="busy === 'held'" @click="hold(true)" />
        <IconButton :label="$t('project.action.drop')" icon="i-material-symbols-close" :loading="busy === 'drop'" @click="drop" />
      </template>
    </span>
  </li>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import HintTip from "bmo-ui/app/components/HintTip.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import SearchText from "bmo-ui/app/components/SearchText.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useProject } from "../../composables/useProject";
import GoalMove from "./GoalMove.vue";
import TagChip from "./TagChip.vue";
import TagPick from "./TagPick.vue";

import type { Goal, Tag, Todo } from "../../../shared/types";

const props = withDefaults(defineProps<{ project: string; todo: Todo; editable: boolean; goals: Goal[] | null; tags: Tag[]; query?: string }>(), { query: "" });

const emit = defineEmits<{ changed: [] }>();

const { t, te } = useI18n();
const { api, attempt } = useProject();

const busy = ref<string | null>(null);

// The item's `tags` label joins the ids of its tags; one the project no longer holds names none.
const carried = computed(() => {
  const ids = (props.todo.labels?.tags ?? "").split(",");
  return props.tags.filter((tag) => ids.includes(tag.id));
});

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

async function pick(tags: string[]): Promise<void> {
  busy.value = "tags";
  if (await attempt(() => api.tagTodo(props.project, props.todo.id, tags))) emit("changed");
  busy.value = null;
}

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
