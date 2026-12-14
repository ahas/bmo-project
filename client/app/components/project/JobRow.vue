<template>
  <!-- One job working an item of the project's queue (`docs/api.md`, 「Jobs」): its state as a mark, its number with
       its item's title, its role, its tags on a line of their own and the key that sets them. -->
  <li class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2">
    <HintTip class="inline-flex shrink-0" :text="word" role="img" :aria-label="word">
      <UIcon :name="STATE_ICONS[job.state]" class="size-5 text-muted" :class="job.state === 'running' ? 'animate-spin' : ''" />
    </HintTip>
    <span class="flex min-w-0 flex-1 flex-col items-start">
      <SearchText class="w-full truncate text-sm text-highlighted" :text="`#${job.id} ${job.title}`" :query="query" />
      <SearchText v-if="job.roleName" class="w-full truncate text-sm text-muted" :text="job.roleName" :query="query" />
      <span v-if="carried.length" class="mt-1 flex max-w-full flex-wrap gap-1">
        <TagChip v-for="tag in carried" :key="tag.id" :tag="tag" :query="query" />
      </span>
    </span>
    <TagPick v-if="editable && tags.length" :tags="tags" :chosen="carried.map((tag) => tag.id)" :busy="busy" @pick="pick" />
  </li>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import HintTip from "bmo-ui/app/components/HintTip.vue";
import SearchText from "bmo-ui/app/components/SearchText.vue";

import { useProject } from "../../composables/useProject";
import TagChip from "./TagChip.vue";
import TagPick from "./TagPick.vue";

import type { Job, JobState, Tag } from "../../../shared/types";

const props = withDefaults(defineProps<{ project: string; job: Job; tags: Tag[]; editable: boolean; query?: string }>(), { query: "" });

const emit = defineEmits<{ changed: [] }>();

const { t } = useI18n();
const { api, attempt } = useProject();

const STATE_ICONS: Record<JobState, string> = {
  starting: "i-material-symbols-schedule-outline",
  running: "i-material-symbols-progress-activity",
  reviewing: "i-material-symbols-rate-review-outline",
  ended: "i-material-symbols-check-circle-outline",
  stopped: "i-material-symbols-stop-circle-outline"
};

const busy = ref(false);
const word = computed(() => t(`project.job_state.${props.job.state}`));
const carried = computed(() => props.tags.filter((tag) => props.job.tags.includes(tag.id)));

async function pick(tags: string[]): Promise<void> {
  busy.value = true;
  if (await attempt(() => api.tagJob(props.project, props.job.id, tags))) emit("changed");
  busy.value = false;
}
</script>
