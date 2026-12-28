<template>
  <!-- One section of the project's settings window, by its key. -->
  <ProjectMembers v-if="props.section === 'members'" :project="props.project" :stamp="props.stamp" />
  <ProjectSupervisors v-else-if="props.section === 'supervisors'" :project="props.project" :stamp="props.stamp" />
  <ProjectWorkers v-else-if="props.section === 'workers'" :project="props.project" :stamp="props.stamp" />
  <ProjectRepositories v-else-if="props.section === 'repositories'" :project="props.project" :stamp="props.stamp" />
  <ProjectIdentity v-else-if="props.section === 'identity'" :project="props.project" :draft="props.draft" @changed="emit('changed')" />
  <ProjectTags v-else-if="props.section === 'tags'" :project="props.project" :stamp="props.stamp" />
  <ProjectPipelines v-else-if="props.section === 'pipelines'" :project="props.project.id" :editable="writing" :stamp="props.stamp" />
  <ProjectKeeping v-else-if="props.section === 'keeping'" :project="props.project" @changed="emit('changed')" @deleted="emit('deleted')" />
  <!-- What another service keeps for the project, drawn by its own bundle. -->
  <section v-else-if="panel" :aria-label="$t(panel.title)">
    <component :is="panel.component" :owner="`${SERVICE}:${props.project.id}`" :editable="writing" :stamp="String(props.stamp)" />
  </section>
</template>

<script setup lang="ts">
import { computed } from "vue";

import { SERVICE } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { panelKey } from "../../domain/settings-sections";
import ProjectIdentity from "./ProjectIdentity.vue";
import ProjectKeeping from "./ProjectKeeping.vue";
import ProjectMembers from "./ProjectMembers.vue";
import ProjectPipelines from "./ProjectPipelines.vue";
import ProjectRepositories from "./ProjectRepositories.vue";
import ProjectSupervisors from "./ProjectSupervisors.vue";
import ProjectTags from "./ProjectTags.vue";
import ProjectWorkers from "./ProjectWorkers.vue";

import type { IdentityDraft } from "../../composables/useIdentityDraft";
import type { OwnerPanel } from "../../composables/useOwnerPanels";
import type { Project } from "../../../shared/types";

const props = defineProps<{ section: string; project: Project; stamp: number; draft: IdentityDraft; panels: OwnerPanel[] }>();

const emit = defineEmits<{ changed: []; deleted: [] }>();

const writing = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));
const panel = computed(() => props.panels.find((one) => panelKey(one) === props.section));
</script>
