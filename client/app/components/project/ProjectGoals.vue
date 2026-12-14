<template>
  <!-- The project's goals and the work of each one (`docs/design.md`, 「Goals」, 「The console surface」): the goals
       on the left in their states with their progress and, at its end, the items belonging to no goal, and on the
       right the chosen goal with its head above its to-dos and then its issues, those naming no goal standing under
       that last row. The chosen goal stands in the address, so a link and the back gesture carry it. -->
  <ChoiceSidebar
    :label="$t('project.heading.goals')"
    :entries="goals === null ? null : entries"
    :chosen="chosen"
    save-id="bmo-project-goals-list"
    :failure="failure"
    :reading="reading"
    :empty-text="$t('project.message.no_goals')"
    opener-in-body
    @choose="choose"
    @retry="load"
  >
    <template #actions>
      <!-- The shut done group is opened and shut from the head of the list: a row of the list is a choice, and
           choosing one closes the list on a phone, which is not what opening a group should do. -->
      <IconButton
        v-if="done.length > 0"
        :label="$t(folded ? 'project.action.unfold_done' : 'project.action.fold_done', { n: countText(done.length) })"
        :icon="folded ? 'i-material-symbols-unfold-more' : 'i-material-symbols-unfold-less'"
        @click="folded = !folded"
      />
      <CreateButton
        v-if="editable"
        contained
        :shortcut="null"
        :label="$t('project.action.new_goal')"
        :disabled="goals === null"
        @click="openEditor(null)"
      />
    </template>

    <template #default="{ opener }">
      <!-- Shaped as the region lands: the heading row over the goal's own rows over its items, each piece at the
           height the real one wears. The frames stand; only what was fetched is held as a bar. -->
      <ContentSkeleton v-if="goals === null" :label="$t('project.status.loading')">
        <div class="flex h-12 items-center border-b border-default px-4"><SkeletonLine size="lg" width="w-1/3" /></div>
        <div class="flex flex-col gap-2 px-4 py-3">
          <SkeletonBar class="h-8 w-28" />
          <SkeletonLine size="base" width="w-2/3" />
          <SkeletonBar class="h-6 w-40" />
        </div>
        <div class="flex h-14 items-center border-t border-default px-4"><SkeletonBar class="h-4 w-1/3" /></div>
        <div class="flex h-14 items-center border-t border-default px-4"><SkeletonBar class="h-4 w-1/4" /></div>
        <div class="flex h-14 items-center border-t border-default px-4"><SkeletonBar class="h-4 w-5/12" /></div>
      </ContentSkeleton>

      <div v-else class="flex min-h-0 flex-1 flex-col">
        <header class="shrink-0">
          <!-- The title row is the body's heading, and its bottom line is the list head's line: at a desk's width the
               two panes' borders land on one straight line. -->
          <div class="flex h-12 shrink-0 items-center gap-2 border-b border-default px-4">
            <component :is="opener" />
            <h2 class="min-w-0 flex-1 truncate text-lg font-medium text-highlighted">{{ head }}</h2>
          </div>

          <!-- What the goal holds stands under that line, one gap between its rows. -->
          <div v-if="goal !== null" class="flex flex-col gap-2 px-4 py-3">
            <div class="flex min-h-9 items-center gap-2">
              <UDropdownMenu :items="stateMenu">
                <UButton size="sm" color="neutral" variant="subtle" trailing-icon="i-material-symbols-arrow-dropdown" :label="stateWord(goal.state)" />
              </UDropdownMenu>
              <!-- The day it is due is read here, so it leads to where it is changed. -->
              <UButton
                v-if="dueWord !== ''"
                size="sm"
                color="neutral"
                variant="ghost"
                icon="i-material-symbols-event-outline"
                class="tabular-nums"
                :label="dueWord"
                @click="openEditor(goal)"
              />
              <span class="ms-auto flex gap-1">
                <IconButton :label="$t('project.action.edit')" icon="i-material-symbols-edit-outline" @click="openEditor(goal)" />
                <IconButton :label="$t('project.action.remove_goal')" icon="i-material-symbols-delete-outline" @click="remove" />
              </span>
            </div>

            <p v-if="goal.why" class="text-sm text-muted" :class="PROSE">{{ goal.why }}</p>

            <p class="flex flex-wrap items-center gap-1 text-sm text-muted">
              <span>{{ $t("project.label.goal_repositories") }}</span>
              <span v-if="goal.repositories.length === 0" class="text-default">{{ $t("project.label.all_repositories") }}</span>
              <template v-else>
                <UBadge v-for="repository in goal.repositories" :key="repository" color="neutral" variant="subtle" size="sm">{{ repository }}</UBadge>
              </template>
            </p>

            <!-- A goal with no items carries no bar and no count: its item area says it has none. -->
            <div v-if="goal.progress.total > 0" class="flex min-h-6 items-center gap-2">
              <UProgress :model-value="percent" :max="100" size="sm" class="w-32" />
              <span class="text-sm text-muted tabular-nums">{{ shown }}</span>
            </div>
          </div>
        </header>

        <div class="flex h-9 shrink-0 items-center gap-2 border-b border-default px-4">
          <h3 class="min-w-0 flex-1 truncate text-sm font-medium text-highlighted">{{ $t("project.view.todos") }}</h3>
          <CreateButton v-if="editable" contained :shortcut="null" :label="$t('project.action.new_todo')" @click="raising = true" />
        </div>

        <div class="min-h-0 flex-1 overflow-y-auto">
          <ContentSkeleton v-if="items === null" :rows="3" list-class="flex flex-col" :label="$t('project.status.loading')">
            <div class="flex h-14 items-center gap-3 px-4">
              <SkeletonBar class="h-4 w-1/3" />
            </div>
          </ContentSkeleton>
          <p v-else-if="items.length === 0" class="border-b border-default px-4 py-10 text-center text-sm text-muted" :class="PROSE">
            {{ goal === null ? $t("project.message.no_todos") : $t("project.message.no_goal_todos") }}
          </p>
          <ul v-else class="flex flex-col">
            <TodoRow
              v-for="item in items"
              :key="item.id"
              :project="project.id"
              :todo="item"
              :goals="goals"
              :editable="editable"
              @changed="load"
            />
          </ul>

          <div class="flex h-9 shrink-0 items-center gap-2 border-b border-default px-4">
            <h3 class="min-w-0 flex-1 truncate text-sm font-medium text-highlighted">{{ $t("project.view.issues") }}</h3>
          </div>
          <form v-if="editable" class="flex flex-wrap gap-2 border-b border-default px-4 py-2" @submit.prevent="raiseIssue">
            <UInput v-model="issueTitle" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.issue')" :aria-label="$t('project.placeholder.issue')" />
            <ChoiceSelect v-model="severity" :items="severityItems" :ui="PICKER_LIST" value-key="value" class="w-28" :aria-label="$t('project.label.severity')" />
            <UButton type="submit" icon="i-material-symbols-add" :label="$t('project.action.raise')" :disabled="issueTitle.trim().length === 0" />
          </form>
          <p v-if="shownIssues !== null && shownIssues.length === 0" class="px-4 py-10 text-center text-sm text-muted" :class="PROSE">{{ $t("project.message.no_issues") }}</p>
          <ul v-else class="flex flex-col">
            <IssueRow
              v-for="issue in shownIssues"
              :key="issue.id"
              :project="project"
              :issue="issue"
              :goals="goals"
              :editable="editable"
              @changed="load"
            />
          </ul>
        </div>
      </div>
    </template>
  </ChoiceSidebar>

  <GoalDialog v-model:open="editing" :project="project.id" :goal="edited" @saved="afterSave" />
  <TodoDialog v-model:open="raising" :project="project" :goal="goal" @raised="load" />
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import ChoiceSidebar from "bmo-ui/app/components/ChoiceSidebar.vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import CreateButton from "bmo-ui/app/components/CreateButton.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";
import { askQuestion } from "bmo-ui/app/domain/question";
import { countText } from "bmo-ui/app/domain/numbers";

import { reaches, useProject } from "../../composables/useProject";
import { PICKER_LIST } from "../../domain/pickers";
import { PROSE } from "../../domain/prose";
import GoalDialog from "./GoalDialog.vue";
import IssueRow from "./IssueRow.vue";
import TodoDialog from "./TodoDialog.vue";
import TodoRow from "./TodoRow.vue";

import type { SideEntry } from "bmo-ui/app/domain/side-parts";
import type { Goal, GoalState, Issue, Project, Severity, Todo } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();
const route = useRoute();
const router = useRouter();

const DAY = 86_400_000;
// The address's word for the items that name no goal, which is what the service answers for `goal` there.
const NONE = "none";
const STATES: GoalState[] = ["active", "planned", "done"];

const goals = ref<Goal[] | null>(null);
const goalless = ref<Todo[] | null>(null);
const issues = ref<Issue[] | null>(null);
const issueTitle = ref("");
const severity = ref<Severity>("normal");
const failure = ref("");
const reading = ref(false);
const folded = ref(true);
const editing = ref(false);
const edited = ref<Goal | null>(null);
const raising = ref(false);

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));
const chosen = computed(() => String(route.query.goal ?? ""));
const goal = computed<Goal | null>(
  () => (chosen.value === NONE ? null : (goals.value ?? []).find((one) => one.id === chosen.value) ?? null)
);
const head = computed(() => (goal.value === null ? t("project.label.no_goal") : goal.value.title));

// What stands on the right: a goal's own items, or the queue's items that name no goal.
const items = computed<Todo[] | null>(() => {
  if (goal.value !== null) {
    const under = goal.value.id;
    return goal.value.todos.map((held) => ({ id: held.itemId, title: held.title, state: held.state, labels: { goal: under } }));
  }
  return chosen.value === NONE ? goalless.value : null;
});

// An issue that names no goal the project holds stands with the items of no goal.
const unfiled = computed<Issue[]>(() => {
  const held = new Set((goals.value ?? []).map((one) => one.id));
  return (issues.value ?? []).filter((issue) => issue.goal === null || !held.has(issue.goal));
});

const shownIssues = computed<Issue[] | null>(() => {
  if (issues.value === null) return null;
  if (goal.value !== null) {
    const under = goal.value.id;
    return issues.value.filter((issue) => issue.goal === under);
  }
  return chosen.value === NONE ? unfiled.value : null;
});

const severityItems = computed(() => (["low", "normal", "high", "critical"] as const).map((value) => ({ label: t(`project.severity.${value}`), value })));

const percent = computed(() => {
  const held = goal.value?.progress;
  return held === undefined || held.total === 0 ? 0 : Math.round((held.done / held.total) * 100);
});

const shown = computed(() => {
  const held = goal.value?.progress;
  if (held === undefined) return "";
  return `${countText(held.done)}/${countText(held.total)} ${countText(percent.value)}%`;
});

function stateWord(state: string): string {
  return t(`project.goal_state.${state}`);
}

const dueWord = computed(() => {
  const due = goal.value?.dueAt ?? null;
  if (due === null) return "";
  const left = Math.ceil((due - Date.now()) / DAY);
  if (left === 0) return t("project.due.today");
  return left > 0 ? t("project.due.left", { n: countText(left) }) : t("project.due.past");
});

// A goal's state is a word about the outcome, never a count of its items: setting the goal done while items still stand says
// how many stand, beside the act itself.
const stateMenu = computed(() => {
  const left = (goal.value?.progress.total ?? 0) - (goal.value?.progress.done ?? 0);
  return STATES.map((state) => ({
    label: stateWord(state),
    icon: goal.value?.state === state ? "i-material-symbols-check" : undefined,
    description: state === "done" && left > 0 ? t("project.message.goal_left", { n: countText(left) }) : undefined,
    onSelect: () => setState(state)
  }));
});

// The list on the left: the goals by state with their progress, the done group shut until it is opened, and the
// items of no goal at its end.
const entries = computed<SideEntry[]>(() => {
  const rows: SideEntry[] = [];
  for (const state of STATES) {
    const group = (goals.value ?? []).filter((one) => one.state === state);
    if (group.length === 0) continue;
    if (state === "done" && folded.value) continue;
    rows.push({ type: "label", label: stateWord(state) });
    rows.push(...group.map((one) => ({ value: one.id, label: one.title, line: lineOf(one) })));
  }
  rows.push({
    value: NONE,
    label: t("project.label.no_goal"),
    line: goalless.value === null ? undefined : t("project.message.item_count", { n: countText(goalless.value.length + unfiled.value.length) })
  });
  return rows;
});

const done = computed(() => (goals.value ?? []).filter((one) => one.state === "done"));

function lineOf(standing: Goal): string | undefined {
  if (standing.progress.total === 0) return undefined;
  const { done, total } = standing.progress;
  return `${countText(done)}/${countText(total)} ${countText(Math.round((done / total) * 100))}%`;
}

function choose(value: string | number): void {
  void router.push({ query: { ...route.query, goal: String(value) } });
}

async function load(): Promise<void> {
  reading.value = goals.value === null;
  failure.value = "";
  try {
    const [held, held2, held3] = await Promise.all([
      api.goals(props.project.id),
      api.todos(props.project.id, { goal: NONE }),
      api.issues(props.project.id)
    ]);
    goals.value = held.items;
    goalless.value = held2.items;
    issues.value = held3.items;
    await stand();
  } catch (error) {
    failure.value = t("project.message.failed");
    failed(error);
  } finally {
    reading.value = false;
  }
}

// The view opens on a goal: the first one under way, else the first standing, else the items of no goal. A goal taken
// out from under the address lands the same way.
async function stand(): Promise<void> {
  const held = goals.value ?? [];
  const here = chosen.value;
  if (here !== "" && (here === NONE || held.some((one) => one.id === here))) return;
  const first = held.find((one) => one.state === "active") ?? held[0];
  await router.replace({ query: { ...route.query, goal: first?.id ?? NONE } });
}

function openEditor(standing: Goal | null): void {
  edited.value = standing;
  editing.value = true;
}

async function afterSave(saved: Goal): Promise<void> {
  folded.value = folded.value && saved.state !== "done";
  await load();
  await router.replace({ query: { ...route.query, goal: saved.id } });
}

async function raiseIssue(): Promise<void> {
  const under = goal.value === null ? {} : { goal: goal.value.id };
  if (await attempt(() => api.raiseIssue(props.project.id, { title: issueTitle.value.trim(), severity: severity.value, ...under }))) {
    issueTitle.value = "";
    await load();
  }
}

async function setState(state: GoalState): Promise<void> {
  const held = goal.value;
  if (held === null) return;
  if (await attempt(() => api.changeGoal(props.project.id, held.id, { state }))) await load();
}

async function remove(): Promise<void> {
  const held = goal.value;
  if (held === null) return;
  const left = held.progress.total - held.progress.done;
  if (
    !(await askQuestion({
      title: t("project.question.remove_goal"),
      item: held.title,
      effect: left > 0 ? `${t("project.question.remove_goal_effect")} · ${t("project.message.goal_left", { n: countText(left) })}` : t("project.question.remove_goal_effect"),
      confirm: t("project.action.delete")
    }))
  )
    return;
  if (!(await attempt(() => api.removeGoal(props.project.id, held.id), t("project.message.goal_removed")))) return;
  goalless.value = null;
  await load();
}

onMounted(load);
</script>
