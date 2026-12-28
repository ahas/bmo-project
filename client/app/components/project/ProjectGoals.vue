<template>
  <!-- The project's goals and the work of each one (`docs/design.md`, 「Goals」, 「The console surface」): the goals
       on the left in their states with their progress, the whole project ahead of them and what belongs to no goal at
       the end, and on the right the
       kind tabs and the search over the chosen goal's head, its jobs as the console's job queue rows, its checklist
       and its issues, those naming no goal standing under that last row. The chosen goal stands in the address, so a
       link and the back gesture carry it. -->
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
      <!-- Shaped as the region lands: the tabs and search over the goal's own rows over its items, each piece at the
           height the real one wears. The frames stand; only what was fetched is held as a bar. -->
      <ContentSkeleton v-if="goals === null" :label="$t('project.status.loading')">
        <div class="@container"><div class="flex h-24 items-center border-b border-default px-4 @sm:h-12"><SkeletonLine size="base" width="w-1/2" /></div></div>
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
          <!-- Where the body holds both, the tabs and the search share the list head's height, so at a desk's width the
               two panes' borders land on one straight line; a narrower body takes the search on a line of its own,
               and a phone stands it beside the list's opener with the tabs under them. -->
          <div :class="TAB_ROW_LINE">
            <div class="flex flex-wrap items-center gap-x-2 px-4">
              <div class="flex max-w-1/2 min-w-0 empty:hidden"><component :is="opener" /></div>
              <UTabs
                v-model="kind"
                :items="kindItems"
                :content="false"
                color="neutral"
                variant="link"
                class="h-12 shrink-0"
                :class="narrow ? 'order-last basis-full' : ''"
                :ui="{ ...TAB_ROW_UI, trigger: `${TAB_ROW_UI.trigger} px-2` }"
                :aria-label="$t('project.aria.kinds')"
              />
              <!-- The search shares the row with the kind tabs; where the row leaves it less than a box needs it
                   stands as the layer's search button, which drops the field at a comfortable width. -->
              <div ref="searchPlace" class="flex h-12 min-w-32 flex-1 items-center">
                <SearchButton v-if="searchFolded" v-model="words" :label="$t('project.view.items')" />
                <UInput v-else v-model="words" icon="i-material-symbols-search" class="w-full" :placeholder="$t('project.placeholder.search')" :aria-label="$t('project.placeholder.search')" />
              </div>
            </div>
          </div>

          <!-- What the goal holds stands under that line, one gap between its rows. -->
          <div v-if="goal !== null" class="flex flex-col gap-2 border-b border-default px-4 py-3" data-goal-head>
            <div class="flex min-h-9 items-center gap-2">
              <UDropdownMenu :items="stateMenu">
                <UButton size="sm" color="neutral" variant="subtle" trailing-icon="i-material-symbols-arrow-drop-down" :label="stateWord(goal.state)" />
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

        <!-- The job list stands outside the sliding panel and is only hidden by the other kinds, so the item an
             address names (`?todo=`) opens in the console's item window whatever kind stands. -->
        <div ref="scroller" class="flex min-h-0 flex-1 flex-col overflow-y-auto">
          <div v-if="rows !== null" v-show="shows('job')" class="shrink-0">
            <div class="flex h-9 items-center gap-2 border-b border-default px-4">
              <h3 class="min-w-0 flex-1 truncate text-sm font-medium text-highlighted">{{ $t("project.entry.job") }}</h3>
              <CreateButton v-if="editable && goal?.state !== 'done'" contained :shortcut="null" :label="$t('project.action.new_job')" @click="raising = true" />
            </div>
            <component :is="rows.component" :items="listed" :query="phrase" />
            <p v-if="jobs !== null && foundJobs.length === 0" class="border-b border-default px-4 py-6 text-center text-sm text-muted" :class="PROSE">
              {{ jobs.length === 0 ? $t("project.message.no_jobs") : $t("project.message.no_matches") }}
            </p>
          </div>

          <TabSlide :at="kindAt" class="shrink-0 grow">
            <div :key="`${chosen}:${kind}`">
              <template v-if="shows('todo')">
                <div class="flex h-9 items-center gap-2 border-b border-default px-4">
                  <h3 class="min-w-0 flex-1 truncate text-sm font-medium text-highlighted">{{ $t("project.view.todos") }}</h3>
                </div>
                <GoalChecklist
                  v-if="lines !== null"
                  :project="project.id"
                  :goal="goal?.id ?? null"
                  :lines="lines"
                  :found="foundLines"
                  :query="phrase"
                  :editable="editable"
                  @kept="keepLine"
                  @removed="dropLine"
                />
              </template>

              <template v-if="shows('issue')">
                <div class="flex h-9 items-center gap-2 border-b border-default px-4">
                  <h3 class="min-w-0 flex-1 truncate text-sm font-medium text-highlighted">{{ $t("project.view.issues") }}</h3>
                </div>
                <form v-if="editable" class="flex flex-wrap gap-2 border-b border-default px-4 py-2" @submit.prevent="raiseIssue">
                  <UInput v-model="issueTitle" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.issue')" :aria-label="$t('project.placeholder.issue')" />
                  <ChoiceSelect v-model="severity" :items="severityItems" :ui="PICKER_LIST" value-key="value" class="w-28" :aria-label="$t('project.label.severity')" />
                  <UButton type="submit" icon="i-material-symbols-add" :label="$t('project.action.raise')" :disabled="issueTitle.trim().length === 0" />
                </form>
                <MovingList class="flex flex-col">
                  <IssueRow
                    v-for="issue in foundIssues"
                    :key="issue.id"
                    :project="project"
                    :issue="issue"
                    :goals="goals"
                    :tags="tags"
                    :editable="editable"
                    :query="phrase"
                    @changed="load"
                  />
                </MovingList>
                <p v-if="shownIssues !== null && foundIssues.length === 0" class="px-4 py-6 text-center text-sm text-muted" :class="PROSE">
                  {{ shownIssues.length === 0 ? $t("project.message.no_issues") : $t("project.message.no_matches") }}
                </p>
              </template>
            </div>
          </TabSlide>
        </div>
      </div>
    </template>
  </ChoiceSidebar>

  <GoalDialog v-model:open="editing" :project="project.id" :goal="edited" @saved="afterSave" />
  <!-- Under the whole project no goal is settled, so the form asks for one. -->
  <TodoDialog v-model:open="raising" :project="project" :goal="chosen === ALL ? undefined : goal" @raised="load" />
</template>

<script setup lang="ts">
import { computed, onActivated, onDeactivated, onMounted, ref, useTemplateRef, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import ChoiceSidebar from "bmo-ui/app/components/ChoiceSidebar.vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import CreateButton from "bmo-ui/app/components/CreateButton.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import MovingList from "bmo-ui/app/components/MovingList.vue";
import SearchButton from "bmo-ui/app/components/SearchButton.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";
import TabSlide from "bmo-ui/app/components/TabSlide.vue";
import { askQuestion } from "bmo-ui/app/domain/question";
import { countLocale, countText } from "bmo-ui/app/domain/numbers";
import { useNarrow } from "bmo-ui/app/domain/screen";
import { useSearchFolds } from "bmo-ui/app/domain/search-fold";
import { TAB_ROW_LINE, TAB_ROW_UI } from "bmo-ui/app/domain/tabs";
import { filterRecords } from "bmo-ui/shared/search";

import { useProject } from "../../composables/useProject";
import { useTodoRows } from "../../composables/useTodoRows";
import { reaches } from "../../domain/access";
import { keptGoal } from "../../domain/list";
import { PICKER_LIST } from "../../domain/pickers";
import { PROSE } from "../../domain/prose";
import GoalChecklist from "./GoalChecklist.vue";
import GoalDialog from "./GoalDialog.vue";
import IssueRow from "./IssueRow.vue";
import TodoDialog from "./TodoDialog.vue";

import type { SideEntry } from "bmo-ui/app/domain/side-parts";
import type { ChecklistEntry, Goal, GoalState, Issue, Project, Severity, Tag, Todo } from "../../../shared/types";

const props = defineProps<{
  project: Project;
  /** Bumped on each read of the project after a change, on which the view reads its own again where it stands. */
  stamp: number;
}>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();
const route = useRoute();
const router = useRouter();
const rows = useTodoRows();
const scroller = useTemplateRef<HTMLElement>("scroller");
const searchPlace = useTemplateRef<HTMLElement>("searchPlace");
// The row gives the search its room after the opener and the kind tabs, so whether a box fits is read off the
// search's own place, not off the screen's kind.
const searchFolded = useSearchFolds(() => searchPlace.value);

const DAY = 86_400_000;
// The address's word for the items that name no goal, which is what the service answers for `goal` there.
const NONE = "none";
// The address's word for everything the project holds, whatever its goal.
const ALL = "all";
const STATES: GoalState[] = ["active", "planned", "done"];
const KINDS = ["all", "job", "todo", "issue"] as const;
type Kind = (typeof KINDS)[number];

const goals = ref<Goal[] | null>(null);
const goalless = ref<Todo[] | null>(null);
const everyJob = ref<Todo[] | null>(null);
const checklist = ref<ChecklistEntry[] | null>(null);
const issues = ref<Issue[] | null>(null);
const tags = ref<Tag[]>([]);
const kind = ref<Kind>("all");
const words = ref("");
const narrow = useNarrow();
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
const kindItems = computed(() => KINDS.map((value) => ({ value, label: t(`project.entry.${value}`) })));
const kindAt = computed(() => KINDS.indexOf(kind.value));
// What is searched for: a number is written with or without its `#`.
const phrase = computed(() => words.value.trim().replace(/^#/, ""));

function shows(one: Kind): boolean {
  return kind.value === "all" || kind.value === one;
}

// The jobs on the right: a goal's own, the whole queue's, or the queue's that name no goal.
const jobs = computed<Todo[] | null>(() => {
  if (goal.value !== null) {
    const under = goal.value.id;
    return goal.value.todos.map((held) => ({ id: held.itemId, title: held.title, state: held.state, labels: { goal: under, tags: (held.tags ?? []).join(",") } }));
  }
  if (chosen.value === ALL) return everyJob.value;
  return chosen.value === NONE ? goalless.value : null;
});

// An issue or a checklist line that names no goal the project holds stands with what has no goal.
function unfiled<T extends { goal: string | null }>(list: T[]): T[] {
  const held = new Set((goals.value ?? []).map((one) => one.id));
  return list.filter((one) => one.goal === null || !held.has(one.goal));
}

function underChosen<T extends { goal: string | null }>(list: T[] | null): T[] | null {
  if (list === null) return null;
  if (goal.value !== null) {
    const under = goal.value.id;
    return list.filter((one) => one.goal === under);
  }
  if (chosen.value === ALL) return list;
  return chosen.value === NONE ? unfiled(list) : null;
}

const shownIssues = computed(() => underChosen(issues.value));
const lines = computed(() => underChosen(checklist.value));

// The search matches the words a row shows, its number and title among them.
function matching<T>(list: T[] | null, texts: (one: T) => string[]): T[] {
  const fields = (one: T) => texts(one).map((text) => ({ label: "", text, shown: true }));
  return filterRecords(list ?? [], fields, phrase.value, countLocale());
}

function tagNames(ids: string[]): string[] {
  return tags.value.filter((tag) => ids.includes(tag.id)).map((tag) => tag.name);
}

const foundJobs = computed(() => matching(jobs.value, (job) => [`#${job.id} ${job.title}`, ...tagNames((job.labels?.tags ?? "").split(","))]));
// The job list is the console's own rows, handed the numbers of the jobs the search leaves.
const listed = computed(() => foundJobs.value.map((job) => Number(job.id)));
const foundLines = computed(() => matching(lines.value, (line) => [line.text]));
const foundIssues = computed(() =>
  matching(shownIssues.value, (issue) => [
    `#${issue.number} ${issue.title}`,
    t(`project.severity.${issue.severity}`),
    t(`project.issue_state.${issue.state}`),
    ...tagNames(issue.tags)
  ])
);

const severityItems = computed(() => (["low", "normal", "high", "critical"] as const).map((value) => ({ label: t(`project.severity.${value}`), value })));

const percent = computed(() => (goal.value === null ? 0 : percentOf(goal.value.progress)));

const shown = computed(() => (goal.value === null ? "" : progressText(goal.value.progress)));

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

// The list on the left: the whole project, the goals by state with their progress, the done group shut until it is
// opened, and what has no goal at its end.
const entries = computed<SideEntry[]>(() => {
  const rows: SideEntry[] = [{ value: ALL, label: t("project.entry.all"), line: countLine(everyJob.value, checklist.value ?? [], issues.value ?? []) }];
  for (const state of STATES) {
    const group = (goals.value ?? []).filter((one) => one.state === state);
    if (group.length === 0) continue;
    if (state === "done" && folded.value) continue;
    rows.push({ type: "label", label: stateWord(state) });
    rows.push(...group.map((one) => ({ value: one.id, label: one.title, line: one.progress.total === 0 ? undefined : progressText(one.progress) })));
  }
  rows.push({
    value: NONE,
    label: t("project.label.no_goal"),
    line: countLine(goalless.value, unfiled(checklist.value ?? []), unfiled(issues.value ?? []))
  });
  return rows;
});

function countLine(jobs: Todo[] | null, ...others: unknown[][]): string | undefined {
  if (jobs === null) return undefined;
  return t("project.message.item_count", { n: countText(others.reduce((sum, list) => sum + list.length, jobs.length)) });
}

const done = computed(() => (goals.value ?? []).filter((one) => one.state === "done"));

function percentOf({ done, total }: Goal["progress"]): number {
  return total === 0 ? 0 : Math.round((done / total) * 100);
}

function progressText(progress: Goal["progress"]): string {
  return `${countText(progress.done)}/${countText(progress.total)} ${countText(percentOf(progress))}%`;
}

function choose(value: string | number): void {
  void router.push({ query: { ...route.query, goal: String(value) } });
}

async function load(): Promise<void> {
  reading.value = goals.value === null;
  failure.value = "";
  try {
    const [ofGoals, ofEvery, ofNoGoal, ofIssues, ofTags, ofChecklist] = await Promise.all([
      api.goals(props.project.id),
      api.todos(props.project.id),
      api.todos(props.project.id, { goal: NONE }),
      api.issues(props.project.id),
      api.tags(props.project.id),
      api.checklist(props.project.id)
    ]);
    tags.value = ofTags.items;
    goals.value = ofGoals.items;
    everyJob.value = ofEvery.items;
    goalless.value = ofNoGoal.items;
    issues.value = ofIssues.items;
    checklist.value = ofChecklist.items;
    await stand();
  } catch (error) {
    failure.value = t("project.message.failed");
    failed(error);
  } finally {
    reading.value = false;
  }
}

// The view opens on a goal still open: the first one under way, else the first planned, else the whole project; never a
// done one. A goal taken out from under the address lands the same way. A goal wanted before the goals are read is
// taken as it is, and the read checks it.
async function stand(wanted = chosen.value): Promise<void> {
  const held = goals.value ?? [];
  const known = wanted !== "" && (goals.value === null || wanted === NONE || wanted === ALL || held.some((one) => one.id === wanted));
  const first = held.find((one) => one.state === "active") ?? held.find((one) => one.state === "planned");
  const next = known ? wanted : (first?.id ?? ALL);
  if (next !== chosen.value) await router.replace({ query: { ...route.query, goal: next } });
}

// A link to the project already open may name no goal (`?at=`), which keeps the one chosen.
watch(
  () => ({ id: route.path.startsWith("/project/") ? String(route.params.id ?? "") : "", goal: chosen.value }),
  (now, before) => {
    const goal = keptGoal(before, now);
    if (goal !== null) void stand(goal);
  }
);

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

// A line the service answered stands in its place at once, ahead of the project's next read.
function keepLine(entry: ChecklistEntry): void {
  const rest = (checklist.value ?? []).filter((one) => one.id !== entry.id);
  checklist.value = [...rest, entry].sort((a, b) => a.position - b.position);
}

function dropLine(id: string): void {
  checklist.value = (checklist.value ?? []).filter((one) => one.id !== id);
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

// The view is read again in place, so its tab, its search and its scroll stand: as the project changes, and on a return
// to it from the panel's other tabs, which keep it built and may have changed what it shows.
let left = false;
// Another goal or kind is another list, which opens at its own top.
watch([chosen, kind], () => {
  if (scroller.value !== null) scroller.value.scrollTop = 0;
});

onDeactivated(() => (left = true));
onActivated(() => {
  if (!left) return;
  left = false;
  void load();
});
watch(() => props.stamp, load);
onMounted(load);
</script>
