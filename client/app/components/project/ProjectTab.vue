<template>
  <!-- One of the project's views as a tab of the right panel (`docs/design.md`, 「The console surface」): each read
       afresh as the project changes, kept apart per project. The goals view reads again where it stands, keeping the
       tab and the words it was filtered by; it holds two regions that each scroll on their own, so it keeps no scroller
       round it, and the others scroll here. The settings view reads again where it stands too, so a window open over
       it stays. -->
  <div class="flex min-h-0 flex-1 flex-col" :class="props.view === 'goals' ? 'overflow-hidden' : 'overflow-y-auto'">
    <p v-if="props.project === null && props.readFailed" class="px-4 py-10 text-center text-sm text-muted" :class="PROSE">{{ $t("project.message.failed") }}</p>
    <div v-else-if="props.project === null" class="p-4" data-project-loading>
      <ContentSkeleton :rows="2" list-class="flex flex-col gap-2" :label="$t('project.status.loading')">
        <SkeletonLine width="w-56" />
      </ContentSkeleton>
    </div>
    <ProjectOverview v-else-if="props.view === 'overview'" :key="key" :project="props.project" @goals="props.onChoose?.('goals')" />
    <ProjectGoals v-else-if="props.view === 'goals'" :key="props.project.id" :project="props.project" :stamp="props.stamp" />
    <ProjectItems v-else-if="props.view === 'items'" :key="key" :project="props.project" :sources="props.sources" :beside="props.beside" />
    <ProjectPeople v-else-if="props.view === 'people'" :key="key" :project="props.project" />
    <ProjectNotices
      v-else-if="props.view === 'notices'"
      :project="props.project"
      :notices="props.notices ?? null"
      :answer="props.answer"
      @done="(item: string) => props.onDone?.(item)"
    />
    <ProjectKind v-else-if="props.kindTab" :key="key" :project="props.project" :tab="props.kindTab" :shares="props.shares" :beside="props.beside" />
    <ProjectSettings v-else :key="props.project.id" :project="props.project" :stamp="props.stamp" @changed="props.onChanged?.()" />
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";

import ProjectGoals from "./ProjectGoals.vue";
import ProjectItems from "./ProjectItems.vue";
import ProjectKind from "./ProjectKind.vue";
import ProjectNotices from "./ProjectNotices.vue";
import ProjectOverview from "./ProjectOverview.vue";
import ProjectPeople from "./ProjectPeople.vue";
import ProjectSettings from "./ProjectSettings.vue";
import { PROSE } from "../../domain/prose";

import type { Notices, Project, Source } from "../../../shared/types";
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
  notices?: Notices | null;
  /** Whether this is the kind's tab a share page a link opened is read in. */
  shares?: boolean;
  /** Whether the tab stands in the console's side panel, beside the project's screen. */
  beside?: boolean;
  /** Opens the place a question is answered in, where the console offers one. */
  answer?: (() => void) | undefined;
  onChoose?: (view: ProjectView) => void;
  onDone?: (item: string) => void;
  onChanged?: () => void;
}>();

const key = computed(() => `${props.project?.id}-${props.stamp}`);
</script>
