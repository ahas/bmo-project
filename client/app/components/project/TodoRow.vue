<template>
  <!-- One TODO item of the project's queue as a plain line (`docs/design.md`, 「The console surface」): its state as a
       mark and a word, its number and title, its tags, and for one who may edit the keys that tag it, move it between
       goals, hold it, release it and drop it. In a narrow pane the word gives way to the title, the mark standing for it. -->
  <li class="@container flex min-h-12 items-center border-b border-default" :class="editable ? 'pe-2' : ''" :data-todo-id="todo.id">
    <button type="button" class="flex min-h-12 min-w-0 flex-1 items-center gap-2 px-4 py-1 text-start transition-colors hover:bg-elevated active:bg-accented focus-inset" @click="open">
      <UIcon :name="STATE_ICONS[todo.state] ?? 'i-material-symbols-help-outline'" class="size-5 shrink-0 text-muted" :class="todo.state === 'leased' ? 'animate-spin' : ''" />
      <span class="shrink-0 whitespace-nowrap text-sm text-muted @max-xs:sr-only @xs:min-w-14">{{ stateWord }}</span>
      <span class="flex min-w-0 flex-1 flex-col items-start">
        <SearchText class="w-full truncate text-sm text-highlighted" :text="`#${todo.id} ${todo.title}`" :query="query" />
        <span v-if="carried.length" class="mt-1 flex max-w-full flex-wrap gap-1">
          <TagChip v-for="tag in carried" :key="tag.id" :tag="tag" :query="query" />
        </span>
      </span>
    </button>
    <span v-if="editable" class="flex shrink-0 items-center">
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
import { useRoute, useRouter } from "vue-router";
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
const route = useRoute();
const router = useRouter();

const busy = ref<string | null>(null);

// The item's `tags` label joins the ids of its tags; one the project no longer holds names none.
const carried = computed(() => {
  const ids = (props.todo.labels?.tags ?? "").split(",");
  return props.tags.filter((tag) => ids.includes(tag.id));
});

// The marks the console's TODO panel gives the same states.
const STATE_ICONS: Record<string, string> = {
  draft: "i-material-symbols-approval-outline",
  open: "i-material-symbols-schedule-outline",
  leased: "i-material-symbols-progress-activity",
  held: "i-material-symbols-pause-circle-outline",
  done: "i-material-symbols-check-circle-outline",
  dropped: "i-material-symbols-block",
  merged: "i-material-symbols-merge"
};

const stateWord = computed(() => (te(`project.todo_state.${props.todo.state}`) ? t(`project.todo_state.${props.todo.state}`) : props.todo.state));

const ended = computed(() => ["done", "dropped", "merged"].includes(props.todo.state));

// The console's panel opens the item its address names (`?todo=`).
function open(): void {
  void router.push({ query: { ...route.query, todo: props.todo.id } });
}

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
