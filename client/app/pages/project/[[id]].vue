<template>
  <!-- The projects (`docs/design.md`, 「The console surface」): the list the reader reads on the left and the chosen
       project's room on the right, the two divided by a splitter whose widths the reader draws to, its views tabs of
       the right panel — the console's side panel where it lends one, at every width, else the screen's own. The refresh
       and the add stand on the first group title's row of the list, and above the list the search, the sort, the show
       of hidden projects and the customize button, which brings out the pinned rows' drag handles and unpin controls. At a desk's width the page opens on
       the project last talked in; on a phone the list and the room each fill the screen, the way back to the list in the room's
       own bar under a console and in the room's head without one. Where the screen's own panel has no width to stand
       beside the room, it is a place of the address (`?tab=`) standing where the room stood, so the back gesture
       closes it. An address naming a goal or a TODO item (`?goal=`, `?todo=`) opens the TODO tab. -->
  <ProjectFrame id="project">
    <template #body>
      <USplitter
        id="bmo-project-split"
        auto-save-id="bmo-project-list"
        :items="regions"
        :ui="{ handle: SPLIT_HANDLE }"
        class="min-h-0 flex-1"
      >
        <template #list>
          <nav
            v-if="listShown"
            class="flex min-h-0 min-w-0 flex-1 flex-col"
            :aria-label="$t('project.aria.list')"
          >
            <p class="sr-only" role="status">{{ arranging ? $t("project.status.arranging") : "" }}</p>
            <!-- What narrows and orders the list, held above it. -->
            <div class="flex h-12 shrink-0 items-center gap-1 border-b border-default px-2">
              <div ref="searchPlace" class="flex min-w-0 flex-1 items-center">
                <span v-if="arranging" class="min-w-0 truncate px-2 text-sm font-medium text-highlighted">{{ $t("project.status.arranging") }}</span>
                <SearchButton v-else-if="searchFolded" v-model="query" size="sm" :label="$t('project.title')" />
                <UInput v-else v-model="query" size="sm" icon="i-material-symbols-search" class="w-full" :placeholder="$t('project.placeholder.search_projects')" :aria-label="$t('project.placeholder.search_projects')" />
              </div>
              <!-- The sort is a value chosen from a list, its control an icon key named by its tooltip. -->
              <UTooltip :text="$t('project.action.sort')">
                <ChoiceSelect
                  :model-value="sort"
                  :items="sortChoices"
                  value-key="value"
                  variant="ghost"
                  size="sm"
                  :trailing="false"
                  :ui="{ base: 'p-1.5', content: 'w-max' }"
                  :aria-label="$t('project.action.sort')"
                  @update:model-value="sortBy"
                >
                  <template #default>
                    <UIcon name="i-material-symbols-sort" class="size-4 shrink-0" />
                  </template>
                </ChoiceSelect>
              </UTooltip>
              <IconButton
                size="sm"
                :label="$t('project.action.show_hidden')"
                icon="i-material-symbols-visibility-outline"
                :color="showHidden ? 'primary' : 'neutral'"
                :variant="showHidden ? 'soft' : 'ghost'"
                :aria-pressed="showHidden"
                @click="showHidden = !showHidden"
              />
              <!-- One button in both states, so the keyboard's focus stays on it: with nothing pinned it is marked
                   disabled rather than switched off, which would drop the focus as arranging ends. -->
              <IconButton
                v-if="arrangeable"
                size="sm"
                :label="$t(arranging ? 'project.action.arranged' : 'project.action.arrange')"
                :icon="arranging ? 'i-material-symbols-check' : 'i-material-symbols-tune'"
                :color="arranging ? 'primary' : 'neutral'"
                :variant="arranging ? 'soft' : 'ghost'"
                :aria-disabled="!arranging && !anyPinned"
                data-arrange
                @click="toggleArranging"
              />
            </div>

            <!-- The list itself, scrolling on its own edge. -->
            <div class="flex min-h-0 flex-1 flex-col overflow-y-auto" @click.capture="stayWhileArranging">
              <!-- The refresh and the add stand on the first group title's row. -->
              <div class="flex shrink-0 items-center ps-4 pe-2 py-2">
                <h2 v-if="heading" class="text-sm font-medium text-muted">{{ $t(`project.group.${heading}`) }}</h2>
                <div class="ms-auto flex items-center gap-1">
                  <UTheme :props="{ button: { size: 'sm' } }">
                    <IconButton :label="$t('common.action.refresh')" icon="i-material-symbols-refresh" :loading="refreshing" @click="refresh" />
                    <CreateButton contained :shortcut="null" :label="$t('project.action.new')" @click="creating = true" />
                  </UTheme>
                </div>
              </div>

              <ContentSkeleton v-if="!listRead" :rows="3" list-class="flex flex-col" :label="$t('project.status.loading')">
                <div class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2">
                  <SkeletonBar class="size-8 rounded-full" />
                  <SkeletonLine width="w-40" />
                </div>
              </ContentSkeleton>

              <div v-else-if="live.length === 0 && archived.length === 0" class="flex flex-col items-center gap-3 px-4 py-16 text-center">
                <UIcon name="i-material-symbols-folder-managed-outline" class="size-10 text-dimmed" />
                <EmptyState :text="$t('project.message.none')" />
              </div>

              <template v-else>
                <EmptyState v-if="sections.length === 0" :text="$t(searching ? 'project.message.no_match' : 'project.message.all_hidden')" class="px-4 py-16" />

                <ProjectRows
                  :pinned="pinned"
                  :rows="rows"
                  :arranging="arranging"
                  :marks="marks"
                  :query="query"
                  :chosen="id"
                  :unread-of="unreadOf"
                  :line-of="lineOf"
                  :address-of="addressOf"
                  @act="act"
                  @moved="putMark"
                />

                <section v-if="hiddenGroup" :aria-label="$t('project.group.hidden')">
                  <h2 v-if="heading !== 'hidden'" class="px-4 pt-4 pb-1 text-sm font-medium text-muted">{{ $t("project.group.hidden") }}</h2>
                  <MovingList filling="unfolds" class="flex flex-col">
                    <li v-for="one in hiddenGroup.projects" :key="one.id">
                      <ProjectRow :project="one" :line="lineOf(one)" :mark="markOf.get(one.id)" :query="query" :chosen="one.id === id" :unread="unreadOf(one)" :to="addressOf(one)" @act="(picked) => act(one, picked)" />
                    </li>
                  </MovingList>
                </section>

                <!-- A search opens the fold, so what it found is seen. -->
                <UCollapsible v-if="putAway.length > 0" :open="archivedOpen || searching" class="mt-2" @update:open="(open: boolean) => (archivedOpen = open)">
                  <UButton color="neutral" variant="ghost" class="w-full justify-start px-4" trailing-icon="i-material-symbols-expand-more" :label="$t('project.group.archived', { n: putAway.length })" />
                  <template #content>
                    <MovingList filling="unfolds" class="flex flex-col">
                      <li v-for="one in putAway" :key="one.id">
                        <ProjectRow :project="one" :line="lineOf(one)" :mark="markOf.get(one.id)" :query="query" :chosen="one.id === id" :unread="unreadOf(one)" :to="addressOf(one)" @act="(picked) => act(one, picked)" />
                      </li>
                    </MovingList>
                  </template>
                </UCollapsible>
              </template>
            </div>
          </nav>
        </template>

        <template #body>
          <div class="flex min-h-0 min-w-0 flex-1">
            <section v-if="roomShown" v-show="!panelShown" class="flex min-h-0 min-w-0 flex-1 flex-col" :aria-label="$t('project.view.chat')">
              <!-- The room's head, only where no console offers a side panel and the screen's own stands in the room's
                   place: the panel's key that opens the views there, and on a phone — the list being gone — the way
                   back to it and the refresh. -->
              <div v-if="offer === null && !asideShown" class="flex h-9 shrink-0 items-center border-b border-default px-2">
                <UTheme :props="{ button: { size: 'sm' } }">
                  <IconButton v-if="narrow" :label="$t('project.action.back')" icon="i-material-symbols-arrow-back" :to="'/project'" />
                  <div class="ms-auto flex items-center gap-1">
                    <IconButton v-if="narrow" :label="$t('common.action.refresh')" icon="i-material-symbols-refresh" :loading="refreshing" @click="refresh" />
                    <IconButton
                      v-if="project !== null && !panelShown"
                      :label="$t('project.action.open_panel')"
                      icon="i-material-symbols-right-panel-open-outline"
                      data-panel-open
                      @click="choose(tab ?? 'overview')"
                    />
                  </div>
                </UTheme>
              </div>

              <div v-if="id === ''" class="flex flex-1 flex-col items-center justify-center gap-3 px-4 text-center">
                <UIcon name="i-material-symbols-forum-outline" class="size-10 text-dimmed" />
                <p class="text-sm text-muted" :class="PROSE">{{ $t("project.message.choose") }}</p>
              </div>

              <div v-else-if="missing" class="flex flex-col items-center gap-3 px-4 py-16 text-center">
                <UIcon name="i-material-symbols-folder-off-outline" class="size-10 text-dimmed" />
                <p class="text-sm text-muted" :class="PROSE">{{ $t("project.message.missing") }}</p>
              </div>

              <div v-else-if="project === null" class="p-4">
                <ContentSkeleton :rows="4" list-class="flex flex-col gap-2" :label="$t('project.status.loading')">
                  <SkeletonLine size="base" width="w-64" />
                </ContentSkeleton>
              </div>

              <template v-else>
                <div v-if="project.archivedAt" role="status" class="flex min-h-10 shrink-0 items-center gap-2 border-b border-default bg-warning/10 px-4 text-sm">
                  <UIcon name="i-material-symbols-inventory-2-outline" class="size-5 shrink-0 text-warning" />
                  <span class="text-highlighted" :class="PROSE">{{ $t("project.message.archived") }}</span>
                </div>
                <ProjectRoom :project="project" :back="narrow && offer !== null" :target="target" @back="router.push('/project')" @went="target = null" />
              </template>
            </section>

            <!-- Where no console lends its side panel, the screen stands its own beside the room from the width the
                 console's stands at, and in the room's place below it. -->
            <aside
              v-if="!lending && tabs.length > 0 && asideShown"
              class="flex w-[26rem] shrink-0 flex-col border-s border-default"
              :aria-label="$t('project.aria.panel')"
              data-project-panel
            >
              <ProjectPanel v-model="shownTab" :tabs="tabs" :actions="panelActions" />
            </aside>
            <div v-else-if="panelShown" role="region" class="flex min-h-0 min-w-0 flex-1 flex-col" :aria-label="$t('project.aria.panel')" data-project-panel>
              <ProjectPanel v-model="shownTab" :tabs="tabs" :actions="panelActions" closable @close="closePanel" />
            </div>
          </div>
        </template>
      </USplitter>

      <NewProjectDialog v-model:open="creating" @made="made" />
      <RenameDialog v-model:open="renameOpen" :project="renaming" @renamed="(one) => kept(one.id)" />
      <ProjectSettingsWindow
        v-if="settled !== null"
        :key="settingsAsk?.turn"
        v-model:open="settingsOpen"
        :project="settled"
        :stamp="stamp"
        :asked="settingsAsk?.asked ?? null"
        @changed="kept(settled.id)"
        @deleted="deleted(settled.id)"
      />
    </template>
  </ProjectFrame>
</template>

<script setup lang="ts">
import { computed, markRaw, onBeforeUnmount, onMounted, ref, shallowRef, useTemplateRef, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import CreateButton from "bmo-ui/app/components/CreateButton.vue";
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import MovingList from "bmo-ui/app/components/MovingList.vue";
import SearchButton from "bmo-ui/app/components/SearchButton.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";
import { relayAddress } from "bmo-ui/app/domain/relay";
import { Refusal } from "bmo-ui/app/domain/relay-failure";
import { useNarrow } from "bmo-ui/app/domain/screen";
import { useSearchFolds } from "bmo-ui/app/domain/search-fold";
import { SPLIT_HANDLE, SIDE_LIST_REGION } from "bmo-ui/app/domain/side-parts";
import { searchPhrase } from "bmo-ui/shared/search";

import NewProjectDialog from "../../components/project/NewProjectDialog.vue";
import ProjectFrame from "../../components/project/ProjectFrame.vue";
import ProjectPanel from "../../components/project/ProjectPanel.vue";
import ProjectRoom from "../../components/project/ProjectRoom.vue";
import ProjectRow from "../../components/project/ProjectRow.vue";
import ProjectRows from "../../components/project/ProjectRows.vue";
import ProjectSettingsWindow from "../../components/project/ProjectSettingsWindow.vue";
import ProjectTab from "../../components/project/ProjectTab.vue";
import RenameDialog from "../../components/project/RenameDialog.vue";
import { useKeeping } from "../../composables/useKeeping";
import { useCarryHold } from "../../composables/useCarryHold";
import { useMarks } from "../../composables/useMarks";
import { useNoticesPanel } from "../../composables/useNoticesPanel";
import { SERVICE, useProject } from "../../composables/useProject";
import { useRoomUnread } from "../../composables/useRoomUnread";
import { useSidePanel } from "../../composables/useSidePanel";
import { useTalks } from "../../composables/useTalks";
import { useTodoPanel } from "../../composables/useTodoPanel";
import { reaches } from "../../domain/access";
import { forgetProject, keepProject, keptProject } from "../../domain/kept-project";
import { PROSE } from "../../domain/prose";
import { named } from "../../domain/kinds";
import { LIST_SORTS, keepSort, listRows, listSections, openingPick, readSort, rowAddress, talkLine } from "../../domain/list";
import { noticeSource } from "../../domain/notices";
import { VIEWS, VIEW_ICONS, askedArrival, askedView, kindTabs } from "../../domain/views";

import type { SplitterItem } from "@nuxt/ui";
import type { LentAction } from "../../composables/useTodoPanel";
import type { LentSideTab } from "../../composables/useSidePanel";
import type { ListSort, MenuAct } from "../../domain/list";
import type { Notices, Project, Source } from "../../../shared/types";
import type { ProjectView } from "../../domain/views";
import type { RoomTarget } from "../../domain/room-frame";

definePageMeta({ key: "project" });

// The service's event types a project's screen reads again on (`docs/api.md`, 「Events」), each its prefix and kind.
const EVENT_PREFIX = "project.";
const EVENT_KINDS = ["changed", "members", "item", "goals", "tags", "context", "workers", "repositories", "pipelines"];
// How often the notices are read again while a project stands chosen: a question or a check arrives from bmo-job,
// which tells this unit nothing of it.
const NOTICES_EVERY_MS = 60_000;
// How long the first draw of the list waits for the talks, so its rows do not jump as they arrive.
const TALKS_WAIT_MS = 300;

const { t, locale } = useI18n();
const { api, failed } = useProject();
const route = useRoute();
const router = useRouter();
const offer = useSidePanel();
const todoPanel = useTodoPanel();
const noticesPanel = useNoticesPanel();

// On a phone the list and the room each fill the screen; the screen's own right panel stands beside the room from
// the width the console's side panel stands beside the page at.
const narrow = useNarrow();
const asideShown = useNarrow("(min-width: 1280px)");

const id = computed(() => String(route.params.id ?? ""));
const listShown = computed(() => !narrow.value || id.value === "");
const roomShown = computed(() => !narrow.value || id.value !== "");

// The list and the room stand side by side behind one splitter at a desk's width, its widths the reader draws to and
// the browser keeps; on a phone the one standing fills the screen, the list while no project is chosen and the room
// once one is.
const regions = computed<SplitterItem[]>(() =>
  narrow.value
    ? listShown.value
      ? [{ id: "project-list", slot: "list", order: 1, minSize: 100, defaultSize: 100 }]
      : [{ id: "project-body", slot: "body", order: 2, minSize: 100, defaultSize: 100 }]
    : [
        { id: "project-list", slot: "list", order: 1, ...SIDE_LIST_REGION },
        { id: "project-body", slot: "body", order: 2, minSize: 100 - SIDE_LIST_REGION.maxSize }
      ]
);

const listRead = ref(false);
const refreshing = ref(false);
const creating = ref(false);
const grouped = ref<Record<"own" | "member" | "unit", Project[]>>({ own: [], member: [], unit: [] });
const archived = ref<Project[]>([]);
const live = computed(() => [...grouped.value.own, ...grouped.value.member, ...grouped.value.unit]);
const { confirmed: readMarks, shown: marks, put: putMark } = useMarks({
  save: ({ project: marked, ...body }) => api.setMarks(marked, body),
  failed,
  settled: () => loadList()
});
const markOf = computed(() => new Map(marks.value.map((mark) => [mark.project, mark])));
const sort = ref<ListSort>(readSort());
const sortChoices = computed(() => LIST_SORTS.map((value) => ({ value, label: t(`project.sort.${value}`) })));
const query = ref("");
const searching = computed(() => searchPhrase(query.value) !== "");
const showHidden = ref(false);
const archivedOpen = ref(false);
const searchPlace = useTemplateRef<HTMLElement>("searchPlace");
const searchFolded = useSearchFolds(() => searchPlace.value);
const arranging = ref(false);
const { talks, readAll: readTalks, heard: heardTalk, stop: stopTalks } = useTalks(api.talks);
// No row moves or changes its line while the order is being changed.
const { value: stoodTalks, hold: holdTalks } = useCarryHold(() => talks.value);
watch(arranging, holdTalks);
const lineOf = (one: Project): string => talkLine(one, stoodTalks.value.get(one.id), (kind) => t(`project.talk.${kind}`));
const sections = computed(() =>
  listSections({
    ...grouped.value,
    archived: archived.value,
    marks: marks.value,
    talks: stoodTalks.value,
    lineOf,
    sort: sort.value,
    query: query.value,
    showHidden: showHidden.value,
    locale: locale.value
  })
);
// The archived stand under their own fold, apart from the groups.
const groups = computed(() => sections.value.filter((section) => section.key !== "archived"));
const putAway = computed(() => sections.value.find((section) => section.key === "archived")?.projects ?? []);
const hiddenGroup = computed(() => groups.value.find((section) => section.key === "hidden"));
const pinned = computed(() => groups.value.find((section) => section.key === "pinned")?.projects ?? []);
const rows = computed(() => listRows(groups.value));
// The first section's title, which stands on the list's top line.
const heading = computed(() => groups.value[0]?.key);

// Read off every listed project, not the ones a search leaves, since arranging empties the search.
const arrangeable = computed(() => arranging.value || live.value.some((one) => !markOf.value.get(one.id)?.hidden));
const anyPinned = computed(() => live.value.some((one) => markOf.value.get(one.id)?.pinned === true && markOf.value.get(one.id)?.hidden !== true));

function toggleArranging(): void {
  if (!arranging.value && !anyPinned.value) return;
  arranging.value = !arranging.value;
  if (arranging.value) query.value = "";
}

/** While the order is being changed a press on a row opens nothing, the keyboard's press among them. */
function stayWhileArranging(event: MouseEvent): void {
  if (!arranging.value || !(event.target instanceof Element) || event.target.closest("a[href]") === null) return;
  event.preventDefault();
  event.stopPropagation();
}

watch(listShown, (shown) => {
  if (!shown) arranging.value = false;
});

function sortBy(picked: ListSort): void {
  sort.value = picked;
  keepSort(picked);
}

const unread = useRoomUnread(() => [...live.value, ...archived.value].flatMap((one) => (one.room === null ? [] : [one.room])));
const unreadOf = (one: Project): number => (one.room === null ? 0 : (unread[one.room] ?? 0));
const addressOf = (one: Project): string => rowAddress(one, { id: id.value, fullPath: route.fullPath });

const project = ref<Project | null>(null);
const missing = ref(false);
// Whether the chosen project's first read failed, so its views say so rather than load on.
const readFailed = ref(false);
// Bumped on each read of the project after a change, so the view standing reads its own afresh.
const stamp = ref(0);
const notices = ref<Notices | null>(null);
// The goal an address asked to see in a project, until its TODO view has shown it.
const asked = shallowRef<{ project: string; goal: string } | null>(null);

// What the console's notices panel lists for the chosen project: its reads and marks are kept under the project.
const noticesOf = computed(() => {
  const standing = project.value;
  const editable = standing !== null && standing.archivedAt === null && reaches(standing.access, "edit");
  return noticeSource({
    name: standing?.id ?? "project",
    queue: standing?.queue ?? "",
    notices: notices.value,
    done: editable ? (items) => checksDone(standing.id, items) : undefined,
    onItem: () => choose("todos")
  });
});
const unreadNotices = noticesPanel?.unread(() => noticesOf.value);
// The views the console lends no panel for do not stand.
const views = VIEWS.filter((view) => (view !== "todos" || todoPanel !== null) && (view !== "notices" || noticesPanel !== null));

// The attached services, none until first read. Where they cannot be read, the screen stands without their parts.
const sources = ref<Source[] | null>(null);
const ofKinds = computed(() => kindTabs(sources.value ?? []));

// The tab the screen's own panel shows: held by the screen while the panel stands beside the room, and the
// address's `?tab=` below that width, where a tab named there stands the panel open in the room's place.
const tab = ref<string>("overview");
const askedTab = computed(() => askedView(String(route.query.tab ?? ""), ofKinds.value, views));
const panelShown = computed(() => offer === null && !asideShown.value && project.value !== null && askedTab.value !== null);
const shownTab = computed<string>({
  get: () => (asideShown.value ? tab.value : (askedTab.value ?? "overview")),
  set: (view) => choose(view)
});
// Where the console offers its side panel the tabs are lent to it at every width, a drawer below the desk's.
const lending = offer !== null;

// The views as tabs of the right panel, none while no project is chosen or the chosen one is missing. They stand
// while it is read, so the console never puts its own tabs in their place between two projects.
const tabs = computed<LentSideTab[]>(() => {
  if (id.value === "" || missing.value) return [];
  const shared = (view: string) => ({
    view,
    sources: sources.value,
    project: project.value,
    readFailed: readFailed.value,
    stamp: stamp.value,
    todoPanel,
    noticesPanel,
    noticeSource: notices.value === null ? undefined : noticesOf.value,
    asked: asked.value?.project === id.value ? asked.value.goal : null,
    beside: lending,
    onChoose: choose,
    onAsked: () => (asked.value = null),
    onSettings: () => openSettings(id.value, null)
  });
  const own: LentSideTab[] = views.map((view) => ({
    value: view,
    label: t(`project.view.${view}`),
    icon: VIEW_ICONS[view],
    count: view === "notices" && project.value !== null && notices.value !== null ? unreadNotices?.value : undefined,
    shares: lending && view === "items" && ofKinds.value.length === 0,
    component: markRaw(ProjectTab),
    props: shared(view)
  }));
  // The console hands a share link to the first tab that takes one, so one tab alone does: the first kind's, else the
  // items'.
  const kinds: LentSideTab[] = ofKinds.value.map((one, index) => ({
    value: one.value,
    label: named(one.kind.name, locale.value) ?? one.kind.kind,
    icon: one.kind.icon,
    shares: lending && index === 0,
    component: markRaw(ProjectTab),
    props: { ...shared(one.value), shares: lending && index === 0, kindTab: one }
  }));
  const after = views.indexOf("items") + 1;
  return [...own.slice(0, after), ...kinds, ...own.slice(after)];
});

// The settings window's door at the end of the panel's tab row, standing once the project is read.
const panelActions = computed<LentAction[]>(() =>
  project.value === null
    ? []
    : [{ label: t("project.action.settings"), icon: "i-material-symbols-settings-outline", onSelect: () => openSettings(id.value, null) }]
);

/** Shows a view: the console's panel opened on it, or the screen's own beside the room; below that width the screen's
 *  own panel opened in the room's place as a step of the history, and moved to another tab in that same step. */
function choose(view: ProjectView | string): void {
  if (offer !== null) {
    offer.choose(view);
    return;
  }
  if (asideShown.value) {
    tab.value = view;
    return;
  }
  const to = { query: { ...route.query, tab: view } };
  void (askedTab.value === null ? router.push(to) : router.replace(to));
}

/** Closes the panel standing in the room's place: back the step that opened it, or to the room where the address
 *  arrived with the panel open. */
function closePanel(): void {
  const rest = { ...route.query };
  delete rest.tab;
  const back = (window.history.state as { back?: unknown } | null)?.back;
  if (typeof back === "string" && back === router.resolve({ query: rest }).fullPath) router.back();
  else void router.replace({ query: rest });
}

// Only the read started last is taken, so an older answer arriving late never puts an order back.
let reads = 0;
let lastRead = Promise.resolve();

function loadList(): Promise<void> {
  reads += 1;
  lastRead = readList(reads);
  return lastRead;
}

async function readList(turn: number): Promise<void> {
  const talked = readTalks();
  try {
    const [own, member, unit, gone, marked] = await Promise.all([
      api.projects({ group: "own", limit: "200" }),
      api.projects({ group: "member", limit: "200" }),
      api.projects({ group: "unit", limit: "200" }),
      api.projects({ archived: "true", limit: "200" }),
      api.marks()
    ]);
    if (turn !== reads) return lastRead;
    grouped.value = { own: own.items, member: member.items, unit: unit.items };
    archived.value = gone.items;
    readMarks.value = marked.items;
  } catch (error) {
    if (turn !== reads) return lastRead;
    failed(error);
  }
  if (!listRead.value) await Promise.race([talked, new Promise((resolve) => setTimeout(resolve, TALKS_WAIT_MS))]);
  listRead.value = true;
}

// A view the address names (`?tab=`) is shown once its project is read, in the console's panel or in the screen's own
// beside the room, so a link opens the very view it names; else the address itself stands the panel open.
let arrivedAt = "";

function showAskedView(): void {
  if (arrivedAt === id.value || !(lending || asideShown.value)) return;
  // A word no view answers to may yet be a kind's, so it waits for the services to be read.
  if (askedTab.value === null && sources.value === null) return;
  arrivedAt = id.value;
  if (askedTab.value !== null) choose(askedTab.value);
}

// A `seeded` read follows a project standing from its list row or the last-talked answer, whose views have only just
// read their own.
async function load(seeded = false): Promise<void> {
  const asked = id.value;
  if (asked === "") {
    project.value = null;
    missing.value = false;
    return;
  }
  try {
    const read = await api.project(asked);
    if (asked !== id.value) return;
    project.value = read;
    keepProject(offer, read);
    missing.value = false;
    readFailed.value = false;
    if (!seeded) stamp.value += 1;
    showAskedView();
  } catch (error) {
    if (asked !== id.value) return;
    if (error instanceof Refusal && error.status === 404) {
      forgetProject(offer, asked);
      project.value = null;
      missing.value = true;
    } else {
      readFailed.value = project.value === null;
      failed(error);
    }
  }
}

async function loadSources(): Promise<void> {
  try {
    sources.value = (await api.sources()).items;
  } catch {
    // A service's part is left out rather than told of as broken; what stood is kept.
    sources.value ??= [];
  }
  if (project.value !== null) showAskedView();
}

async function loadNotices(): Promise<void> {
  const asked = id.value;
  if (asked === "" || missing.value) return;
  try {
    const read = await api.notices(asked);
    if (asked !== id.value) return;
    notices.value = read;
  } catch {
    // The notices are read again on the next round; a failed read leaves what stood.
  }
}

// A changed project is read again by the screen and by its row in the list.
function changed(): void {
  void load();
  void loadList();
}

const { archive, restore, remove } = useKeeping((_, run) => run());
const renaming = ref<Project | null>(null);
const renameOpen = ref(false);

// A project changed from its row: the list is read again, and the screen's views where it is the open one.
function kept(changedId: string): void {
  if (changedId === id.value) changed();
  else void loadList();
}

async function deleted(gone: string): Promise<void> {
  settingsOpen.value = false;
  await loadList();
  if (gone === id.value) await router.push("/project");
}

async function deleteProject(one: Project): Promise<void> {
  if (await remove(one)) await deleted(one.id);
}

// The settings window stands over the screen for the project it was opened on, mounted afresh at each opening.
const settingsAsk = ref<{ project: string; asked: string | null; turn: number } | null>(null);
const settingsOpen = ref(false);
const settled = computed<Project | null>(() => {
  const wanted = settingsAsk.value?.project;
  if (wanted === undefined) return null;
  if (project.value?.id === wanted) return project.value;
  return [...live.value, ...archived.value].find((one) => one.id === wanted) ?? null;
});

function openSettings(chosen: string, asked: string | null): void {
  settingsAsk.value = { project: chosen, asked, turn: (settingsAsk.value?.turn ?? 0) + 1 };
  settingsOpen.value = true;
}

async function act(one: Project, picked: MenuAct): Promise<void> {
  switch (picked) {
    case "pin":
    case "unpin":
      return putMark({ project: one.id, pinned: picked === "pin" });
    case "hide":
    case "unhide":
      return putMark({ project: one.id, hidden: picked === "hide" });
    case "rename":
      renaming.value = one;
      renameOpen.value = true;
      return;
    case "settings":
      openSettings(one.id, null);
      return;
    case "archive":
    case "restore":
      if (await (picked === "archive" ? archive : restore)(one)) kept(one.id);
      return;
    case "delete":
      return deleteProject(one);
  }
}

async function checksDone(chosen: string, items: string[]): Promise<number> {
  const { cleared } = await api.checksDone(chosen, items);
  void loadNotices();
  return cleared;
}

async function refresh(): Promise<void> {
  refreshing.value = true;
  try {
    await Promise.all([loadList(), load(), loadNotices(), loadSources()]);
  } finally {
    refreshing.value = false;
  }
}

// The screen stands at the bare project address or under one of its projects only while the reader is on this
// screen; once they have left, the redirect back to the last-talked project belongs to no address but this one.
const onProject = computed(() => route.path === "/project" || route.path.startsWith("/project/"));

// At a desk's width the bare address opens the project last talked in, or the first the list holds where no room
// has spoken; on a phone it stays the list.
let picking = false;
// The first read of the list, and the project the last-talked read named, which stands where no row is read yet.
let firstList = Promise.resolve();
let lastTalked: Project | null = null;

async function pickLastTalked(): Promise<void> {
  if (picking || !onProject.value || narrow.value || id.value !== "") return;
  picking = true;
  try {
    const last = await api.lastTalked();
    const pick = await openingPick(last.project, firstList, () => groups.value);
    if (!onProject.value || id.value !== "" || narrow.value) return;
    lastTalked = last.project;
    if (pick !== null) await router.replace(`/project/${encodeURIComponent(pick)}`);
  } catch (error) {
    failed(error);
  } finally {
    picking = false;
  }
}

function made(one: Project): void {
  void loadList();
  void router.push(`/project/${encodeURIComponent(one.id)}`);
}

// The project's changes as they come: a change by another member, or a step the beat finished, reads it again.
let source: EventSource | null = null;
const timer = shallowRef<ReturnType<typeof setInterval> | null>(null);

function listen(): void {
  source?.close();
  source = new EventSource(relayAddress(SERVICE, "/events"));
  const heard = (message: MessageEvent<string>): void => {
    try {
      const event = JSON.parse(message.data) as { projectId?: string };
      if (message.type === `${EVENT_PREFIX}changed`) void loadList();
      if (message.type === `${EVENT_PREFIX}members` && event.projectId !== undefined) heardTalk(event.projectId);
      if (event.projectId === id.value) {
        void load();
        void loadNotices();
      }
    } catch {
      // An event that does not read is passed over.
    }
  };
  for (const kind of EVENT_KINDS) source.addEventListener(`${EVENT_PREFIX}${kind}`, heard);
  // A talk changes the list alone, so it reads neither the project nor its notices.
  source.addEventListener(`${EVENT_PREFIX}talked`, (message: MessageEvent<string>) => {
    try {
      const { projectId } = JSON.parse(message.data) as { projectId?: string };
      if (projectId !== undefined) heardTalk(projectId);
    } catch {
      // An event that does not read is passed over.
    }
  });
  // What was said while the stream was down was not heard.
  let opened = false;
  source.addEventListener("open", () => {
    if (opened) void readTalks();
    opened = true;
  });
}

// What an address comes to name is taken once and off it, so the same link pressed again goes there again: a message
// (`?at=`) is kept for the chosen project's room, a former members or settings tab opens the settings window, and a
// goal or a TODO item (`?goal=`, `?todo=`) opens the TODO tab whatever `?tab=` says. `?todo=` itself stays, for the
// TODO panel to open the item. All in one step of the address, since a second one read off the old address would put
// back what the first took off.
const target = shallowRef<RoomTarget | null>(null);

function takeAddress(): void {
  if (!onProject.value || id.value === "") return;
  const { at, goal, tab: named } = route.query;
  const rest = { ...route.query };
  if (typeof at === "string") {
    target.value = { project: id.value, at };
    delete rest.at;
  }
  const arrival = todoPanel === null ? null : askedArrival(route.query);
  // Members and settings were tabs, and their former addresses open the settings window there.
  if (named === "people" || named === "settings") {
    openSettings(id.value, named === "people" ? "people" : "project");
    delete rest.tab;
  }
  // The screen's own panel standing in the room's place is open only while the address names its tab.
  const inPlace = offer === null && !asideShown.value;
  if (arrival !== null) {
    if (arrival.goal !== null) asked.value = { project: id.value, goal: arrival.goal };
    delete rest.goal;
    if (inPlace) rest.tab = "todos";
    else delete rest.tab;
  }
  if (typeof at === "string" || goal !== undefined || rest.tab !== route.query.tab) void router.replace({ query: rest, hash: route.hash });
  if (arrival !== null && !inPlace) choose("todos");
}
watch([id, () => route.query.at, () => route.query.goal, () => route.query.todo, () => route.query.tab], takeAddress);

watch(id, (chosen) => {
  if (!onProject.value) return;
  if (target.value?.project !== chosen) target.value = null;
  if (settingsAsk.value?.project !== chosen) settingsOpen.value = false;
  const row = [...live.value, ...archived.value].find((one) => one.id === chosen) ?? (lastTalked?.id === chosen ? lastTalked : null);
  lastTalked = null;
  project.value = row;
  notices.value = null;
  missing.value = false;
  readFailed.value = false;
  void load(row !== null);
  void loadNotices();
  void pickLastTalked();
});
watch(narrow, () => void pickLastTalked());

// The tabs are lent once the screen stands in a browser, read again as they change, and given back as it goes.
let release: (() => void) | null = null;

// Grown to the width the screen's own panel stands beside the room at, the tab the address named is the one shown
// there.
watch(asideShown, (wide) => {
  if (offer === null && wide && askedTab.value !== null) choose(askedTab.value);
});

onMounted(() => {
  // Stood before the tabs are lent, so a return shows the project at once while it is read again.
  const kept = keptProject(offer, id.value);
  project.value = kept;
  release = offer?.lend(() => tabs.value, () => panelActions.value) ?? null;
  takeAddress();
  firstList = loadList();
  void pickLastTalked();
  void load(kept !== null);
  void loadNotices();
  void loadSources();
  listen();
  timer.value = setInterval(() => void loadNotices(), NOTICES_EVERY_MS);
});
onBeforeUnmount(() => {
  release?.();
  source?.close();
  stopTalks();
  if (timer.value !== null) clearInterval(timer.value);
});
</script>