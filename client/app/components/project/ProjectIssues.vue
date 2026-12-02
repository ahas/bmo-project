<template>
  <!-- The project's issues (`docs/design.md`, 「Issues」): open ones first and the most severe first among them, each
       opened in place with its body, its thread and the keys that move its state; a new one raised from the top. -->
  <div class="flex flex-col pb-(--bmo-create-room)">
    <form v-if="editable" class="flex flex-wrap gap-2 border-b border-default px-4 py-2" @submit.prevent="raise">
      <UInput v-model="title" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.issue')" :aria-label="$t('project.placeholder.issue')" />
      <ChoiceSelect v-model="severity" :items="severityItems" :ui="PICKER_LIST" value-key="value" class="w-28" :aria-label="$t('project.label.severity')" />
      <UButton type="submit" icon="i-material-symbols-add" :label="$t('project.action.raise')" :disabled="title.trim().length === 0" />
    </form>

    <p v-if="read && issues.length === 0" class="px-4 py-10 text-center text-sm text-muted" :class="PROSE">{{ $t("project.message.no_issues") }}</p>

    <ul class="flex flex-col">
      <li v-for="issue in issues" :key="issue.id" class="border-b border-default">
        <button type="button" class="flex min-h-14 w-full items-center gap-3 px-4 py-2 text-start transition-colors hover:bg-elevated focus-inset" :aria-expanded="opened?.id === issue.id" @click="toggle(issue)">
          <UBadge :color="severityColor(issue.severity)" variant="subtle" size="sm" class="shrink-0">{{ $t(`project.severity.${issue.severity}`) }}</UBadge>
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-highlighted">#{{ issue.number }} {{ issue.title }}</span>
            <span class="truncate text-sm text-muted">{{ $t(`project.issue_state.${issue.state}`) }}</span>
          </span>
        </button>

        <div v-if="opened?.id === issue.id" class="flex flex-col gap-3 px-4 pb-4">
          <p v-if="opened.body" class="whitespace-pre-line text-sm" :class="PROSE">{{ opened.body }}</p>
          <div v-if="editable" class="flex flex-wrap gap-2">
            <UButton v-for="state in nextStates(opened.state)" :key="state" size="sm" color="neutral" variant="outline" :label="$t(`project.issue_to.${state}`)" :loading="moving === state" @click="move(opened, state)" />
          </div>
          <div v-if="editable">
            <UButton size="sm" color="neutral" variant="ghost" icon="i-material-symbols-add-task" :label="$t('project.action.todo_from_issue')" @click="raisingFor = opened.id" />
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
          <form v-if="editable" class="flex gap-2" @submit.prevent="comment(opened)">
            <UInput v-model="commentText" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.comment')" :aria-label="$t('project.placeholder.comment')" />
            <UButton type="submit" color="neutral" variant="outline" :label="$t('project.action.comment')" :disabled="commentText.trim().length === 0" />
          </form>
        </div>
      </li>
    </ul>

    <TodoDialog :open="raisingFor !== null" :project="props.project" :issue="raisingFor" @update:open="(now: boolean) => { if (!now) raisingFor = null; }" @raised="raisedFromIssue" />
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";

import { reaches, useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";
import { PICKER_LIST } from "../../domain/pickers";
import TodoDialog from "./TodoDialog.vue";

import type { Issue, IssueState, Project, Severity } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const issues = ref<Issue[]>([]);
const opened = ref<Issue | null>(null);
const read = ref(false);
const title = ref("");
const severity = ref<Severity>("normal");
const commentText = ref("");
const moving = ref<IssueState | null>(null);
// The issue a TODO item is being raised from, while its dialog stands.
const raisingFor = ref<string | null>(null);

async function raisedFromIssue(): Promise<void> {
  const issue = opened.value;
  raisingFor.value = null;
  if (issue !== null) opened.value = await api.issue(props.project.id, issue.id);
}

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));
const severityItems = computed(() => (["low", "normal", "high", "critical"] as const).map((value) => ({ label: t(`project.severity.${value}`), value })));

function severityColor(value: Severity): "neutral" | "info" | "warning" | "error" {
  return ({ low: "neutral", normal: "info", high: "warning", critical: "error" } as const)[value];
}

function nextStates(state: IssueState): IssueState[] {
  return (["open", "in-progress", "resolved", "closed"] as const).filter((other) => other !== state);
}

async function load(): Promise<void> {
  try {
    issues.value = (await api.issues(props.project.id)).items;
    read.value = true;
  } catch (error) {
    failed(error);
  }
}

async function toggle(issue: Issue): Promise<void> {
  if (opened.value?.id === issue.id) {
    opened.value = null;
    return;
  }
  try {
    opened.value = await api.issue(props.project.id, issue.id);
    commentText.value = "";
  } catch (error) {
    failed(error);
  }
}

async function raise(): Promise<void> {
  if (await attempt(() => api.raiseIssue(props.project.id, { title: title.value.trim(), severity: severity.value }))) {
    title.value = "";
    await load();
  }
}

async function move(issue: Issue, state: IssueState): Promise<void> {
  moving.value = state;
  if (await attempt(() => api.changeIssue(props.project.id, issue.id, { state }))) {
    opened.value = await api.issue(props.project.id, issue.id);
    await load();
  }
  moving.value = null;
}

async function comment(issue: Issue): Promise<void> {
  if (await attempt(() => api.comment(props.project.id, issue.id, commentText.value))) {
    commentText.value = "";
    opened.value = await api.issue(props.project.id, issue.id);
  }
}

onMounted(load);
</script>
