<template>
  <!-- The project's TODO queue in bmo-job (`docs/design.md`, 「What a project carries」): its items in their order with
       their states, each held, released or dropped from here, and a new one raised, open to be worked at once on the
       reader's worker of its role or the model named. -->
  <div class="flex flex-col pb-(--bmo-create-room)">
    <div v-if="editable" class="flex border-b border-default px-4 py-2">
      <UButton icon="i-material-symbols-add-task" :label="$t('project.action.new_todo')" @click="raising = true" />
    </div>

    <p v-if="read && todos.length === 0" class="px-4 py-10 text-center text-sm text-muted" :class="PROSE">{{ $t("project.message.no_todos") }}</p>

    <ul class="flex flex-col">
      <li v-for="todo in todos" :key="todo.id" class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2">
        <UTooltip :text="stateWord(todo.state)">
          <UIcon :name="stateIcon(todo.state)" class="size-5 shrink-0 text-muted" :class="todo.state === 'leased' ? 'animate-spin' : ''" :aria-label="stateWord(todo.state)" role="img" />
        </UTooltip>
        <span class="min-w-0 flex-1 truncate text-highlighted">{{ todo.title }}</span>
        <template v-if="editable && !ended(todo.state)">
          <IconButton v-if="todo.state === 'held'" :label="$t('project.action.release')" icon="i-material-symbols-play-arrow-outline" :loading="busy === todo.id" @click="hold(todo.id, false)" />
          <IconButton v-else :label="$t('project.action.hold')" icon="i-material-symbols-pause-outline" :loading="busy === todo.id" @click="hold(todo.id, true)" />
          <IconButton :label="$t('project.action.drop')" icon="i-material-symbols-close" :loading="busy === `drop-${todo.id}`" @click="drop(todo.id, todo.title)" />
        </template>
      </li>
    </ul>

    <TodoDialog v-model:open="raising" :project="props.project" @raised="load" />
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { reaches, useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";
import TodoDialog from "./TodoDialog.vue";

import type { Project, Todo } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

const { t, te } = useI18n();
const { api, failed, attempt } = useProject();

const todos = ref<Todo[]>([]);
const read = ref(false);
const raising = ref(false);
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

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));

function ended(state: string): boolean {
  return state === "done" || state === "dropped" || state === "merged";
}

async function load(): Promise<void> {
  try {
    todos.value = (await api.todos(props.project.id)).items;
    read.value = true;
  } catch (error) {
    failed(error);
  }
}

async function hold(item: string, held: boolean): Promise<void> {
  busy.value = item;
  if (await attempt(() => api.holdTodo(props.project.id, item, held))) await load();
  busy.value = null;
}

async function drop(item: string, title: string): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.drop_todo"), item: title, confirm: t("project.action.drop") }))) return;
  busy.value = `drop-${item}`;
  if (await attempt(() => api.closeTodo(props.project.id, item, t("project.message.dropped_reason")))) await load();
  busy.value = null;
}

onMounted(load);
</script>
