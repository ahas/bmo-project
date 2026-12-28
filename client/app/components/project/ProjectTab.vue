<template>
  <!-- One of the project's views as a tab of the right panel (`docs/design.md`, 「The console surface」): each read
       afresh as the project changes, kept apart per project. The TODO and notices views are the console's own panels,
       which scroll themselves and read again where they stand; the others scroll here. -->
  <div class="flex min-h-0 flex-1 flex-col" :class="props.view === 'todos' || props.view === 'notices' ? 'overflow-hidden' : 'overflow-y-auto'">
    <p v-if="props.project === null && props.readFailed" class="px-4 py-10 text-center text-sm text-muted" :class="PROSE">{{ $t("project.message.failed") }}</p>
    <div v-else-if="props.project === null" class="p-4" data-project-loading>
      <ContentSkeleton :rows="2" list-class="flex flex-col gap-2" :label="$t('project.status.loading')">
        <SkeletonLine width="w-56" />
      </ContentSkeleton>
    </div>
    <ProjectOverview v-else-if="props.view === 'overview'" :key="key" :project="props.project" @goals="props.onChoose?.('todos')" @settings="props.onSettings?.()" />
    <ProjectTodos
      v-else-if="props.view === 'todos' && props.todoPanel"
      :key="props.project.id"
      :project="props.project"
      :panel="props.todoPanel"
      :stamp="props.stamp"
      :asked="props.asked"
      :on-asked="props.onAsked"
    />
    <template v-else-if="props.view === 'notices' && props.noticesPanel">
      <component :is="props.noticesPanel.component" v-if="props.noticeSource" :key="props.project.id" :source="props.noticeSource" />
      <div v-else class="p-4">
        <ContentSkeleton :rows="2" list-class="flex flex-col gap-2" :label="$t('project.status.loading')">
          <SkeletonLine width="w-56" />
        </ContentSkeleton>
      </div>
    </template>
    <ProjectItems v-else-if="props.view === 'items'" :key="key" :project="props.project" :sources="props.sources" :beside="props.beside" />
    <ProjectKind v-else-if="props.kindTab" :key="key" :project="props.project" :tab="props.kindTab" :shares="props.shares" :beside="props.beside" />
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";

import ProjectItems from "./ProjectItems.vue";
import ProjectKind from "./ProjectKind.vue";
import ProjectOverview from "./ProjectOverview.vue";
import ProjectTodos from "./ProjectTodos.vue";
import { PROSE } from "../../domain/prose";

import type { NoticesPanelOffer } from "../../composables/useNoticesPanel";
import type { TodoPanelOffer } from "../../composables/useTodoPanel";
import type { Project, Source } from "../../../shared/types";
import type { NoticeSource } from "../../domain/notices";
import type { KindTab, ProjectView } from "../../domain/views";

const props = defineProps<{
  view: string;
  /** The kind the view holds, where it is a kind's tab. */
  kindTab?: KindTab | undefined;
  /** The attached services; none until first read. */
  sources: Source[] | null;
  /** None while the chosen project is read. */
  project: Project | null;
  readFailed?: boolean;
  /** Bumped on each read of the project after a change, so the view standing reads its own afresh. */
  stamp: number;
  todoPanel?: TodoPanelOffer | null;
  noticesPanel?: NoticesPanelOffer | null;
  /** None until the project's notices are read, so none is taken as read or absent before then. */
  noticeSource?: NoticeSource | undefined;
  /** The goal an address asked to see, until the TODO view has shown it. */
  asked?: string | null;
  /** Whether this is the kind's tab a share page a link opened is read in. */
  shares?: boolean;
  /** Whether the tab stands in the console's side panel, beside the project's screen. */
  beside?: boolean;
  onChoose?: (view: ProjectView) => void;
  onAsked?: () => void;
  onSettings?: () => void;
}>();

const key = computed(() => `${props.project?.id}-${props.stamp}`);
</script>
