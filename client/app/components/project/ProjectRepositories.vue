<template>
  <!-- The repositories the project includes (`docs/design.md`, 「What a project carries」). -->
  <div class="flex flex-col gap-6">
    <section class="flex flex-col gap-2" aria-labelledby="project-repositories">
      <h2 id="project-repositories" class="sr-only">{{ $t("project.heading.repositories") }}</h2>
      <form v-if="managing" class="flex gap-2" @submit.prevent="include">
        <div class="min-w-0 flex-1">
          <ChoicePick v-model="repository" kind="repositories" :without="repositories.map((included) => included.repository)" :placeholder="$t('project.placeholder.repository')" :aria-label="$t('project.placeholder.repository')" />
        </div>
        <UButton type="submit" :label="$t('project.action.include')" :disabled="repository === ''" />
      </form>
      <p v-if="read === 'failed'" :class="[EMPTY, PROSE]">{{ $t("project.message.failed") }}</p>
      <ContentSkeleton v-else-if="read === 'waiting'" list-class="flex flex-col" :label="$t('project.status.reading')">
        <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><SkeletonBar class="size-5 shrink-0 rounded" /><SkeletonLine width="w-32" /></div>
      </ContentSkeleton>
      <EmptyState v-else-if="repositories.length === 0" class="py-2" :text="$t('project.message.no_repositories')" />
      <ul class="flex flex-col">
        <li v-for="included in repositories" :key="included.repository" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-code" class="size-5 shrink-0 text-muted" />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-sm text-highlighted">{{ included.repository }}</span>
          </span>
          <IconButton v-if="managing" :label="$t('project.action.leave_out')" icon="i-material-symbols-close" @click="leaveOut(included.repository)" />
        </li>
      </ul>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";

import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { EMPTY, PROSE } from "../../domain/prose";
import ChoicePick from "./ChoicePick.vue";

import type { Project, Repository } from "../../../shared/types";

const props = defineProps<{
  project: Project;
  /** Bumped on each read of the project after a change, on which the lists are read again. */
  stamp: number;
}>();

const { api, failed, attempt } = useProject();

const repositories = ref<Repository[]>([]);
const read = ref<"waiting" | "read" | "failed">("waiting");
const repository = ref("");

const managing = computed(() => props.project.archivedAt === null && reaches(props.project.access, "manage"));

async function load(): Promise<void> {
  try {
    repositories.value = (await api.repositories(props.project.id)).items;
    read.value = "read";
  } catch (error) {
    if (read.value === "waiting") read.value = "failed";
    failed(error);
  }
}

async function act(run: () => Promise<unknown>, clear: () => void): Promise<void> {
  if (await attempt(run)) {
    clear();
    await load();
  }
}

const include = () => act(() => api.include(props.project.id, repository.value), () => (repository.value = ""));
const leaveOut = (name: string) => act(() => api.leaveOut(props.project.id, name), () => {});

watch(() => props.stamp, load);
onMounted(load);
</script>
