<template>
  <!-- The workers the project has (`docs/design.md`, 「What a project carries」): each role marked as the reader's own
       or default, with the declared ones and the copies of members' global seats. -->
  <div class="flex flex-col gap-6">
    <section class="flex flex-col gap-2" aria-labelledby="project-workers">
      <h2 id="project-workers" class="sr-only">{{ $t("project.heading.workers") }}</h2>
      <form v-if="editable" class="flex flex-wrap gap-2" @submit.prevent="declare">
        <div class="w-40">
          <ChoicePick v-model="agentRole" kind="roles" :placeholder="$t('project.label.role')" :aria-label="$t('project.label.role')" />
        </div>
        <div class="min-w-0 flex-1 basis-48">
          <ChoicePick v-model="agentModel" kind="models" :placeholder="$t('project.placeholder.model')" :aria-label="$t('project.placeholder.model')" :empty="$t('project.message.no_models')" />
        </div>
        <UButton type="submit" :label="$t('project.action.declare')" :disabled="agentRole === '' || agentModel === ''" :loading="busy === 'declare'" />
      </form>
      <p v-if="read === 'failed'" :class="[EMPTY, PROSE]">{{ $t("project.message.failed") }}</p>
      <ContentSkeleton v-else-if="read === 'waiting'" list-class="flex flex-col" :label="$t('project.status.reading')">
        <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><span class="min-w-0 flex-1"><SkeletonLine width="w-24" /></span><SkeletonBar class="h-5 w-10 shrink-0 rounded" /></div>
      </ContentSkeleton>
      <EmptyState v-else-if="roleLines.length === 0" class="py-2" :text="$t('project.message.no_workers')" />
      <ul class="flex flex-col">
        <template v-for="line in roleLines" :key="line.role">
          <li class="flex min-h-12 items-center gap-3 border-b border-default py-2" :data-role-line="line.role">
            <span class="min-w-0 flex-1 truncate text-sm font-medium text-highlighted">{{ line.label }}</span>
            <UBadge color="neutral" variant="subtle" size="sm">{{ $t(line.own ? "project.seats.own" : "project.seats.default") }}</UBadge>
          </li>
          <li v-for="worker in line.workers" :key="worker.agent" class="flex min-h-12 items-center gap-3 border-b border-default py-2 pl-4">
            <UAvatar v-bind="faceOf(worker.label ?? worker.agent, { icon: AGENT_FACE })" class="shrink-0" />
            <span class="flex shrink-0 gap-1">
              <UBadge color="neutral" variant="outline" size="sm">{{ $t("project.mark.agent") }}</UBadge>
              <UBadge v-if="worker.copiedFrom" color="neutral" variant="subtle" size="sm">{{ $t("project.mark.default") }}</UBadge>
            </span>
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate text-sm text-highlighted">{{ worker.label ?? worker.agent }}</span>
              <span class="truncate text-sm text-muted">{{ people.nameOf(worker.account) }}</span>
              <span v-if="worker.overrides.length > 0" class="flex flex-col gap-1 pt-1" data-worker-overrides>
                <span class="text-xs text-muted">{{ $t("project.override.heading") }}</span>
                <span class="flex flex-wrap gap-1">
                  <template v-for="setting in worker.overrides" :key="setting">
                    <UButton
                      v-if="editable && worker.mine"
                      color="neutral"
                      variant="subtle"
                      size="xs"
                      icon="i-material-symbols-undo"
                      :label="$t(`project.override.setting.${setting}`)"
                      :title="$t('project.override.follow')"
                      :aria-label="$t('project.override.follow_of', { name: worker.label ?? worker.agent, setting: $t(`project.override.setting.${setting}`) })"
                      :disabled="busy !== null"
                      :loading="busy === `follow:${worker.agent}:${setting}`"
                      data-worker-follow
                      @click="follow(worker.agent, setting)"
                    />
                    <UBadge v-else color="neutral" variant="subtle" size="sm">{{ $t(`project.override.setting.${setting}`) }}</UBadge>
                  </template>
                </span>
              </span>
            </span>
            <!-- This project's own rest switch: resting stops the seat asking for this project's work of its own, and
                 a job named for it still goes out on it. Taking it off is another thing. -->
            <USwitch
              v-if="editable"
              color="neutral"
              :model-value="worker.rest"
              :label="$t('project.action.rest')"
              :loading="busy === `rest:${worker.agent}`"
              :disabled="busy !== null"
              :aria-label="$t('project.action.rest_of', { name: worker.label ?? worker.agent })"
              data-worker-rest
              @update:model-value="(on: boolean) => void rest(worker.agent, on)"
            />
            <IconButton v-if="editable && !worker.copiedFrom" :label="$t('project.action.take_off')" icon="i-material-symbols-close" @click="takeOff(worker.agent)" />
          </li>
        </template>
      </ul>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";

import { usePeople } from "../../composables/usePeople";
import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { EMPTY, PROSE } from "../../domain/prose";
import { faceOf } from "../../domain/pickers";
import ChoicePick from "./ChoicePick.vue";

import type { Choice, Project, Worker } from "../../../shared/types";

// The face an agent wears where it keeps none of its own.
const AGENT_FACE = "i-material-symbols-smart-toy-outline";

const props = defineProps<{
  project: Project;
  /** Bumped on each read of the project after a change, on which the lists are read again. */
  stamp: number;
}>();

const { api, failed, attempt } = useProject();
const people = usePeople();

const workers = ref<Worker[]>([]);
const roles = ref<Choice[]>([]);
const read = ref<"waiting" | "read" | "failed">("waiting");
const busy = ref<string | null>(null);
const agentRole = ref("coder");
const agentModel = ref("");

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));

// Every role, and any a worker still stands under that agency answers no more, each with its workers. A role is the
// reader's own where they declared one of its workers; it is default otherwise, their copies not counting.
const roleLines = computed(() => {
  const labels = new Map(roles.value.map((role) => [role.value, role.label]));
  for (const worker of workers.value) if (!labels.has(worker.role)) labels.set(worker.role, worker.role);

  return [...labels].map(([role, label]) => {
    const under = workers.value.filter((worker) => worker.role === role);
    return { role, label, own: under.some((worker) => worker.mine && !worker.copiedFrom), workers: under };
  });
});

async function load(): Promise<void> {
  try {
    const id = props.project.id;
    const [w, c] = await Promise.all([api.workers(id), api.choices("roles")]);
    workers.value = w.items;
    roles.value = c.items;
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

async function declare(): Promise<void> {
  busy.value = "declare";
  await act(
    () => api.declareWorker(props.project.id, { role: agentRole.value.trim(), settings: { model: agentModel.value.trim() } }),
    () => (agentModel.value = "")
  );
  busy.value = null;
}
const takeOff = (name: string) => act(() => api.takeOffWorker(props.project.id, name), () => {});
async function rest(name: string, on: boolean): Promise<void> {
  busy.value = `rest:${name}`;
  await act(() => api.restWorker(props.project.id, name, on), () => {});
  busy.value = null;
}
async function follow(name: string, setting: string): Promise<void> {
  busy.value = `follow:${name}:${setting}`;
  await act(() => api.followWorker(props.project.id, name, [setting]), () => {});
  busy.value = null;
}

watch(() => props.stamp, load);
onMounted(load);
</script>
