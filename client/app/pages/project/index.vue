<template>
  <!-- The projects the reader reads (`docs/design.md`, 「The console surface」): their own, those they are a member of
       and those of their units, each group apart, and the archived ones under a fold. -->
  <ProjectFrame id="project-list" :heading="$t('project.title')" :refreshing="refreshing" @refresh="load">
    <template #actions>
      <CreateButton :label="$t('project.action.new')" @click="creating = true" />
    </template>

    <template #body>
      <div class="min-h-0 flex-1 overflow-y-auto pb-(--bmo-create-room)">
        <ContentSkeleton v-if="!read" :rows="3" list-class="flex flex-col" :label="$t('project.status.loading')">
          <div class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2">
            <SkeletonBar class="size-5 rounded" />
            <SkeletonLine size="base" width="w-48" />
          </div>
        </ContentSkeleton>

        <div v-else-if="live.length === 0 && archived.length === 0" class="flex flex-col items-center gap-3 px-4 py-16 text-center">
          <UIcon name="i-material-symbols-folder-managed-outline" class="size-10 text-dimmed" />
          <p class="text-sm text-muted" :class="PROSE">{{ $t("project.message.none") }}</p>
        </div>

        <template v-else>
          <section v-for="group in groups" :key="group.key" :aria-label="$t(`project.group.${group.key}`)">
            <h2 class="px-4 pt-4 pb-1 text-sm font-medium text-muted">{{ $t(`project.group.${group.key}`) }}</h2>
            <ul class="flex flex-col">
              <li v-for="project in group.projects" :key="project.id">
                <ProjectRow :project="project" />
              </li>
            </ul>
          </section>

          <UCollapsible v-if="archived.length > 0" class="mt-2">
            <UButton color="neutral" variant="ghost" class="w-full justify-start px-4" trailing-icon="i-material-symbols-expand-more" :label="$t('project.group.archived', { n: archived.length })" />
            <template #content>
              <ul class="flex flex-col">
                <li v-for="project in archived" :key="project.id">
                  <ProjectRow :project="project" />
                </li>
              </ul>
            </template>
          </UCollapsible>
        </template>
      </div>

      <NewProjectDialog v-model:open="creating" @made="made" />
    </template>
  </ProjectFrame>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import CreateButton from "bmo-ui/app/components/CreateButton.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";

import NewProjectDialog from "../../components/project/NewProjectDialog.vue";
import ProjectFrame from "../../components/project/ProjectFrame.vue";
import ProjectRow from "../../components/project/ProjectRow.vue";
import { useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";

import type { Project } from "../../../shared/types";

definePageMeta({ key: "project" });

const { api, failed } = useProject();
const router = useRouter();

const read = ref(false);
const refreshing = ref(false);
const creating = ref(false);
const grouped = ref<Record<"own" | "member" | "unit", Project[]>>({ own: [], member: [], unit: [] });
const archived = ref<Project[]>([]);

const live = computed(() => [...grouped.value.own, ...grouped.value.member, ...grouped.value.unit]);
const groups = computed(() =>
  (["own", "member", "unit"] as const).map((key) => ({ key, projects: grouped.value[key] })).filter((group) => group.projects.length > 0)
);

async function load(): Promise<void> {
  refreshing.value = true;
  try {
    const [own, member, unit, gone] = await Promise.all([
      api.projects({ group: "own", limit: "200" }),
      api.projects({ group: "member", limit: "200" }),
      api.projects({ group: "unit", limit: "200" }),
      api.projects({ archived: "true", limit: "200" })
    ]);
    grouped.value = { own: own.items, member: member.items, unit: unit.items };
    archived.value = gone.items;
    read.value = true;
  } catch (error) {
    failed(error);
  } finally {
    refreshing.value = false;
  }
}

function made(project: Project): void {
  void router.push(`/project/${encodeURIComponent(project.id)}`);
}

onMounted(load);
</script>
