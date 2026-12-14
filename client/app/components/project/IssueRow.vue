<template>
  <!-- One issue of the project (`docs/design.md`, 「Issues」): opened in place with its body, its thread and the keys
       that move its state, and moved between goals from the trailing end. -->
  <li class="border-b border-default">
    <div class="flex min-h-14 items-center gap-3" :class="movable ? 'pe-4' : ''">
      <button type="button" class="flex min-h-14 min-w-0 flex-1 items-center gap-3 px-4 py-2 text-start transition-colors hover:bg-elevated focus-inset" :aria-expanded="opened !== null" @click="toggle">
        <UBadge :color="severityColor(issue.severity)" variant="subtle" size="sm" class="shrink-0">{{ $t(`project.severity.${issue.severity}`) }}</UBadge>
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate text-highlighted">#{{ issue.number }} {{ issue.title }}</span>
          <span class="truncate text-sm text-muted">{{ $t(`project.issue_state.${issue.state}`) }}</span>
        </span>
      </button>
      <GoalMove v-if="movable" :goals="goals ?? []" :standing="under?.id ?? null" @move="moveTo" />
    </div>

    <div v-if="opened !== null" class="flex flex-col gap-3 px-4 pb-4">
      <p v-if="opened.body" class="whitespace-pre-line text-sm" :class="PROSE">{{ opened.body }}</p>
      <div v-if="editable" class="flex flex-wrap gap-2">
        <UButton v-for="state in nextStates(opened.state)" :key="state" size="sm" color="neutral" variant="outline" :label="$t(`project.issue_to.${state}`)" :loading="moving === state" @click="move(state)" />
      </div>
      <div v-if="editable">
        <UButton size="sm" color="neutral" variant="ghost" icon="i-material-symbols-add-task" :label="$t('project.action.todo_from_issue')" @click="raising = true" />
      </div>
      <ul v-if="opened.todos.length" class="flex flex-col gap-1 text-sm">
        <li v-for="todo in opened.todos" :key="todo.itemId" class="flex items-center gap-2">
          <UBadge color="neutral" variant="outline" size="sm">{{ $te(`project.todo_state.${todo.state}`) ? $t(`project.todo_state.${todo.state}`) : todo.state }}</UBadge>
          <span class="truncate">{{ todo.title }}</span>
        </li>
      </ul>
      <ul class="flex flex-col gap-2">
        <li v-for="comment in opened.comments ?? []" :key="comment.id" class="rounded bg-elevated px-3 py-2 text-sm">
          <span class="block text-sm text-muted">{{ comment.by }}</span>
          <span class="whitespace-pre-line" :class="PROSE">{{ comment.body }}</span>
        </li>
      </ul>
      <form v-if="editable" class="flex gap-2" @submit.prevent="comment">
        <UInput v-model="commentText" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.comment')" :aria-label="$t('project.placeholder.comment')" />
        <UButton type="submit" color="neutral" variant="outline" :label="$t('project.action.comment')" :disabled="commentText.trim().length === 0" />
      </form>
      <!-- An issue under a goal raises its item there, so the dialog asks for a goal only where the issue names none. -->
      <TodoDialog v-model:open="raising" :project="project" :issue="issue.id" :goal="under ?? undefined" @raised="raisedFromIssue" />
    </div>
  </li>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";

import { useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";
import GoalMove from "./GoalMove.vue";
import TodoDialog from "./TodoDialog.vue";

import type { Goal, Issue, IssueState, Project, Severity } from "../../../shared/types";

const props = defineProps<{ project: Project; issue: Issue; goals: Goal[] | null; editable: boolean }>();

const emit = defineEmits<{ changed: [] }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const opened = ref<Issue | null>(null);
const commentText = ref("");
const moving = ref<IssueState | null>(null);
const raising = ref(false);

const movable = computed(() => props.editable && props.goals !== null);
const under = computed(() => props.goals?.find((goal) => goal.id === props.issue.goal) ?? null);

function severityColor(value: Severity): "neutral" | "info" | "warning" | "error" {
  return ({ low: "neutral", normal: "info", high: "warning", critical: "error" } as const)[value];
}

function nextStates(state: IssueState): IssueState[] {
  return (["open", "in-progress", "resolved", "closed"] as const).filter((other) => other !== state);
}

async function toggle(): Promise<void> {
  if (opened.value !== null) {
    opened.value = null;
    return;
  }
  try {
    opened.value = await api.issue(props.project.id, props.issue.id);
    commentText.value = "";
  } catch (error) {
    failed(error);
  }
}

async function move(state: IssueState): Promise<void> {
  moving.value = state;
  if (await attempt(() => api.changeIssue(props.project.id, props.issue.id, { state }))) {
    opened.value = await api.issue(props.project.id, props.issue.id);
    emit("changed");
  }
  moving.value = null;
}

async function moveTo(goal: string | null): Promise<void> {
  if (await attempt(() => api.changeIssue(props.project.id, props.issue.id, { goal }), t("project.message.issue_moved"))) emit("changed");
}

async function comment(): Promise<void> {
  if (await attempt(() => api.comment(props.project.id, props.issue.id, commentText.value))) {
    commentText.value = "";
    opened.value = await api.issue(props.project.id, props.issue.id);
  }
}

async function raisedFromIssue(): Promise<void> {
  opened.value = await api.issue(props.project.id, props.issue.id);
  emit("changed");
}
</script>
