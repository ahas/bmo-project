<template>
  <!-- One of the project's views as a tab of the right panel (`docs/design.md`, 「The console surface」): each read
       afresh as the project changes, kept apart per project. The goals view holds two regions that each scroll on
       their own, so it keeps no scroller round it; the others scroll here. -->
  <div class="flex min-h-0 flex-1 flex-col" :class="props.view === 'goals' ? 'overflow-hidden' : 'overflow-y-auto'">
    <ProjectOverview v-if="props.view === 'overview'" :key="key" :project="props.project" @goals="props.onChoose?.('goals')" />
    <ProjectGoals v-else-if="props.view === 'goals'" :key="key" :project="props.project" />
    <ProjectTodos v-else-if="props.view === 'todos'" :key="key" :project="props.project" />
    <ProjectItems v-else-if="props.view === 'items'" :key="key" :project="props.project" />
    <ProjectIssues v-else-if="props.view === 'issues'" :key="key" :project="props.project" />
    <ProjectPeople v-else-if="props.view === 'people'" :key="key" :project="props.project" />
    <ProjectNotices
      v-else-if="props.view === 'notices'"
      :project="props.project"
      :notices="props.notices ?? null"
      :answer="props.answer"
      @done="(item: string) => props.onDone?.(item)"
    />
    <ProjectArtifacts v-else-if="props.view === 'artifacts'" :key="key" :project="props.project" :shares="props.shares" />
    <ProjectSettings v-else :key="key" :project="props.project" @changed="props.onChanged?.()" />
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";

import ProjectArtifacts from "./ProjectArtifacts.vue";
import ProjectGoals from "./ProjectGoals.vue";
import ProjectIssues from "./ProjectIssues.vue";
import ProjectItems from "./ProjectItems.vue";
import ProjectNotices from "./ProjectNotices.vue";
import ProjectOverview from "./ProjectOverview.vue";
import ProjectPeople from "./ProjectPeople.vue";
import ProjectSettings from "./ProjectSettings.vue";
import ProjectTodos from "./ProjectTodos.vue";

import type { Notices, Project } from "../../../shared/types";
import type { ProjectView } from "../../domain/views";

const props = defineProps<{
  view: ProjectView;
  project: Project;
  /** Bumped on each read of the project, so the view standing reads its own afresh. */
  stamp: number;
  notices?: Notices | null;
  /** Whether a share page a link opened is read in the artifacts tab, as the console's panel does. */
  shares?: boolean;
  /** Opens the place a question is answered in, where the console offers one. */
  answer?: (() => void) | undefined;
  onChoose?: (view: ProjectView) => void;
  onDone?: (item: string) => void;
  onChanged?: () => void;
}>();

const key = computed(() => `${props.project.id}-${props.stamp}`);
</script>
