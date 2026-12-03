<template>
  <!-- One project (`docs/design.md`, 「The console surface」): what it is and where it is going, the things it links,
       its issues, its TODO queue, who is in it and what it carries, and its settings, each a view of its own. -->
  <ProjectFrame id="project-one" :heading="project?.name ?? ''" back="/project" :refreshing="refreshing" @refresh="load">
    <template #body>
      <div v-if="project === null && !missing" class="p-4">
        <ContentSkeleton :rows="4" list-class="flex flex-col gap-2" :label="$t('project.status.loading')">
          <SkeletonLine size="base" width="w-64" />
        </ContentSkeleton>
      </div>

      <div v-else-if="missing" class="flex flex-col items-center gap-3 px-4 py-16 text-center">
        <UIcon name="i-material-symbols-folder-off-outline" class="size-10 text-dimmed" />
        <p class="text-sm text-muted" :class="PROSE">{{ $t("project.message.missing") }}</p>
      </div>

      <div v-else-if="project" ref="split" class="flex min-h-0 flex-1">
        <!-- At a desk's width the room stands on the left and the views on the right, the edge between them dragged to
             the width the reader keeps; on a phone the room is a view. -->
        <template v-if="!narrow">
          <section class="flex shrink-0 flex-col" :class="dragging ? 'pointer-events-none select-none' : ''" :style="{ width: `${roomWidth}px` }" :aria-label="$t('project.view.chat')">
            <ProjectRoom :project="project" />
          </section>
          <RoomSplitter v-model:width="roomWidth" :min="ROOM_MIN_PX" :max="roomMax" @dragging="dragging = $event" />
        </template>

        <div class="flex min-h-0 min-w-0 flex-1 flex-col">
        <div v-if="project.archivedAt" role="status" class="flex min-h-10 shrink-0 items-center gap-2 border-b border-default bg-warning/10 px-4 text-sm">
          <UIcon name="i-material-symbols-inventory-2-outline" class="size-5 shrink-0 text-warning" />
          <span class="text-highlighted" :class="PROSE">{{ $t("project.message.archived") }}</span>
        </div>

        <div class="shrink-0 overflow-x-auto overflow-y-hidden border-b border-default [scrollbar-width:none]">
          <UTabs v-model="view" :items="views" :content="false" variant="link" size="sm" class="min-w-max px-2" />
        </div>

        <!-- The goals view holds two regions that each scroll on their own, so the page keeps no scroller round it;
             the views that grow with their content scroll here. -->
        <div class="flex min-h-0 flex-1 flex-col" :class="view === 'goals' ? 'overflow-hidden' : 'overflow-y-auto'">
          <ProjectRoom v-if="view === 'chat'" :project="project" />
          <ProjectOverview v-else-if="view === 'overview'" :key="`o-${stamp}`" :project="project" />
          <ProjectItems v-else-if="view === 'items'" :key="`i-${stamp}`" :project="project" />
          <ProjectIssues v-else-if="view === 'issues'" :key="`s-${stamp}`" :project="project" />
          <ProjectGoals v-else-if="view === 'goals'" :key="`go-${stamp}`" :project="project" />
          <ProjectTodos v-else-if="view === 'todos'" :key="`t-${stamp}`" :project="project" />
          <ProjectPeople v-else-if="view === 'people'" :key="`p-${stamp}`" :project="project" />
          <ProjectSettings v-else :key="`g-${stamp}`" :project="project" @changed="load" />
        </div>
        </div>
      </div>
    </template>
  </ProjectFrame>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";
import { relayAddress } from "bmo-ui/app/domain/relay";
import { useNarrow } from "bmo-ui/app/domain/screen";

import ProjectFrame from "../../components/project/ProjectFrame.vue";
import ProjectGoals from "../../components/project/ProjectGoals.vue";
import ProjectIssues from "../../components/project/ProjectIssues.vue";
import ProjectItems from "../../components/project/ProjectItems.vue";
import ProjectOverview from "../../components/project/ProjectOverview.vue";
import ProjectPeople from "../../components/project/ProjectPeople.vue";
import ProjectRoom from "../../components/project/ProjectRoom.vue";
import ProjectSettings from "../../components/project/ProjectSettings.vue";
import ProjectTodos from "../../components/project/ProjectTodos.vue";
import RoomSplitter from "../../components/project/RoomSplitter.vue";
import { SERVICE, useProject } from "../../composables/useProject";
import { Refusal } from "../../domain/api";
import { PROSE } from "../../domain/prose";

import type { Project } from "../../../shared/types";

definePageMeta({ key: "project-one" });

// The service's event types a project's screen reads again on (`docs/api.md`, 「Events」), each its prefix and kind.
const EVENT_PREFIX = "project.";
const EVENT_KINDS = ["changed", "members", "item", "issue", "goals", "context", "workers", "repositories"];

const VIEWS = ["chat", "overview", "goals", "todos", "items", "issues", "people", "settings"] as const;

type View = (typeof VIEWS)[number];

const DEFAULT_VIEW: View = "overview";

const { t } = useI18n();
const { api, failed } = useProject();
const route = useRoute();
const router = useRouter();

const project = ref<Project | null>(null);
const missing = ref(false);
const refreshing = ref(false);
// The view stands in the address, so a link opens the very view a reader was on and the back gesture walks out of
// it. The goal chosen inside the goals view is the goals view's own to keep.
const view = computed<View>({
  get: () => {
    const named = String(route.query.tab ?? "");
    return VIEWS.includes(named as View) ? (named as View) : DEFAULT_VIEW;
  },
  set: (value) => {
    const { tab: _tab, goal: _goal, ...rest } = route.query;
    void router.replace({ query: value === DEFAULT_VIEW ? rest : { ...rest, tab: value } });
  }
});
// Bumped on each read, so the view standing reads its own afresh.
const stamp = ref(0);

const id = computed(() => String(route.params.id ?? ""));
// On a phone the room is one of the views; at a desk's width it stands beside them.
const narrow = useNarrow();
const views = computed(() => VIEWS.filter((value) => narrow.value || value !== "chat").map((value) => ({ label: t(`project.view.${value}`), value })));

// The room's width at a desk, the reader's own across visits: never narrower than a room reads at, and leaving the
// views at least as much.
const ROOM_MIN_PX = 320;
const VIEWS_MIN_PX = 360;
const ROOM_WIDTH_KEY = "bmo-project-room-width";
const split = ref<HTMLElement | null>(null);
const splitWidth = ref(0);
const roomMax = computed(() => Math.max(ROOM_MIN_PX, splitWidth.value - VIEWS_MIN_PX));
const storedWidth = ref(480);
const roomWidth = computed({
  get: () => Math.min(roomMax.value, Math.max(ROOM_MIN_PX, storedWidth.value)),
  set: (width: number) => {
    storedWidth.value = width;
    localStorage.setItem(ROOM_WIDTH_KEY, String(width));
  },
});
// Made once the page stands in a browser, and set on the split as it comes and goes with the project's read.
let sizing: ResizeObserver | null = null;
watch(split, (now, was) => {
  if (was) sizing?.unobserve(was);
  if (now) sizing?.observe(now);
});
const dragging = ref(false);

// A desk's width leaves no room view to stand in, so the overview stands in its place.
watch(narrow, (now) => {
  if (!now && view.value === "chat") view.value = "overview";
});

async function load(): Promise<void> {
  refreshing.value = true;
  try {
    project.value = await api.project(id.value);
    missing.value = false;
    stamp.value += 1;
  } catch (error) {
    if (error instanceof Refusal && error.status === 404) missing.value = true;
    else failed(error);
  } finally {
    refreshing.value = false;
  }
}

// The project's changes as they come: a change by another member, or a step the beat finished, reads it again.
let source: EventSource | null = null;

function listen(): void {
  source?.close();
  source = new EventSource(relayAddress(SERVICE, "/events"));
  const heard = (message: MessageEvent<string>): void => {
    try {
      const event = JSON.parse(message.data) as { projectId?: string };
      if (event.projectId === id.value) void load();
    } catch {
      // An event that does not read is passed over.
    }
  };
  for (const kind of EVENT_KINDS) source.addEventListener(`${EVENT_PREFIX}${kind}`, heard);
}

watch(id, load);
onMounted(() => {
  const kept = Number(localStorage.getItem(ROOM_WIDTH_KEY));
  if (kept > 0) storedWidth.value = kept;
  sizing = new ResizeObserver(([entry]) => (splitWidth.value = entry?.contentRect.width ?? 0));
  if (split.value) sizing.observe(split.value);
  void load();
  listen();
});
onBeforeUnmount(() => {
  source?.close();
  sizing?.disconnect();
});
</script>
