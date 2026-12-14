<template>
  <!-- One TODO item of the project's queue (`docs/design.md`, 「The console surface」), drawn as the kit's item row:
       its state and its tags as chips under the title, and for one who may edit the keys that tag it, move it between
       goals, hold it, release it and drop it. -->
  <ItemRow :id="todo.id" :title="todo.title" :query="query" :narrow="narrow" :data-todo-id="todo.id" @open="open">
    <template v-if="props.editable" #actions>
      <TagPick v-if="tags.length" :tags="tags" :chosen="carried.map((tag) => tag.id)" :busy="busy === 'tags'" @pick="pick" />
      <template v-if="!ended">
        <GoalMove v-if="props.goals !== null" :goals="props.goals" :standing="todo.labels?.goal ?? null" @move="moveTo" />
        <IconButton v-if="todo.state === 'held'" :label="$t('project.action.release')" icon="i-material-symbols-play-arrow-outline" :loading="busy === 'held'" @click="hold(false)" />
        <IconButton v-else :label="$t('project.action.hold')" icon="i-material-symbols-pause-outline" :loading="busy === 'held'" @click="hold(true)" />
        <IconButton :label="$t('project.action.drop')" icon="i-material-symbols-close" :loading="busy === 'drop'" @click="drop" />
      </template>
    </template>

    <template #chips>
      <UBadge :color="face.color" variant="subtle" size="sm" :icon="face.icon" :ui="{ leadingIcon: todo.state === 'leased' ? 'animate-spin' : '' }" :label="stateWord(todo.state)" data-item-state-chip />
      <TagChip v-for="tag in carried" :key="tag.id" :tag="tag" :query="query" />
    </template>
  </ItemRow>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import ItemRow from "bmo-ui/app/components/ItemRow.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useProject } from "../../composables/useProject";
import GoalMove from "./GoalMove.vue";
import TagChip from "./TagChip.vue";
import TagPick from "./TagPick.vue";

import type { Goal, Tag, Todo } from "../../../shared/types";

const props = withDefaults(defineProps<{ project: string; todo: Todo; editable: boolean; goals: Goal[] | null; tags: Tag[]; query?: string; narrow?: boolean }>(), { query: "", narrow: false });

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

// The colours and marks the console's TODO panel gives the same places.
const STATE_FACES: Record<string, { color: "neutral" | "primary" | "success" | "warning"; icon: string }> = {
  draft: { color: "warning", icon: "i-material-symbols-approval-outline" },
  open: { color: "neutral", icon: "i-material-symbols-schedule-outline" },
  leased: { color: "primary", icon: "i-material-symbols-progress-activity" },
  held: { color: "neutral", icon: "i-material-symbols-pause-circle-outline" },
  done: { color: "success", icon: "i-material-symbols-check-circle-outline" },
  dropped: { color: "neutral", icon: "i-material-symbols-block" },
  merged: { color: "neutral", icon: "i-material-symbols-merge" }
};

const face = computed(() => STATE_FACES[props.todo.state] ?? { color: "neutral" as const, icon: "i-material-symbols-help-outline" });

function stateWord(state: string): string {
  return te(`project.todo_state.${state}`) ? t(`project.todo_state.${state}`) : state;
}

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
