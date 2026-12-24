<template>
  <!-- What waits on the project's people (`docs/design.md`, 「The console surface」): the questions its jobs put to a
       person and still wait on, each answered where the console answers questions, and the checks left on its items
       whose work is done, each leaving once marked done. -->
  <div class="flex flex-col">
    <div v-if="props.notices === null" class="p-4">
      <ContentSkeleton :rows="2" list-class="flex flex-col gap-2" :label="$t('project.status.loading')">
        <SkeletonLine width="w-56" />
      </ContentSkeleton>
    </div>

    <p v-else-if="props.notices.questions.length === 0 && props.notices.checks.length === 0" class="px-4 py-10 text-center text-sm text-muted" :class="PROSE">
      {{ $t("project.message.no_notices") }}
    </p>

    <template v-else>
      <section v-if="props.notices.questions.length > 0" :aria-label="$t('project.heading.questions')">
        <h2 class="px-4 pt-4 pb-1 text-sm font-medium text-muted">{{ $t("project.heading.questions") }}</h2>
        <ul class="flex flex-col">
          <li v-for="question in props.notices.questions" :key="question.id" class="flex flex-col gap-1 border-b border-default px-4 py-3" data-notice-question>
            <span class="truncate text-sm text-muted">#{{ question.itemId }} {{ question.title }}</span>
            <p class="text-sm text-highlighted whitespace-pre-line" :class="PROSE">{{ question.text }}</p>
            <div v-if="props.answer" class="flex justify-end">
              <UButton color="neutral" variant="outline" :label="$t('project.action.answer')" @click="props.answer()" />
            </div>
          </li>
        </ul>
      </section>

      <section v-if="props.notices.checks.length > 0" :aria-label="$t('project.heading.checks')">
        <h2 class="px-4 pt-4 pb-1 text-sm font-medium text-muted">{{ $t("project.heading.checks") }}</h2>
        <ul class="flex flex-col">
          <li v-for="check in props.notices.checks" :key="check.itemId" class="flex flex-col gap-1 border-b border-default px-4 py-3" data-notice-check>
            <span class="truncate text-sm text-muted">#{{ check.itemId }} {{ check.title }}</span>
            <p class="text-sm text-highlighted whitespace-pre-line" :class="PROSE">{{ check.check }}</p>
            <div v-if="editable" class="flex justify-end">
              <UButton
                color="neutral"
                variant="outline"
                icon="i-material-symbols-check"
                :label="$t('project.action.check_done')"
                :aria-label="$t('project.aria.check_done', { id: check.itemId })"
                :loading="marking.includes(check.itemId)"
                @click="markDone(check.itemId)"
              />
            </div>
          </li>
        </ul>
      </section>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";

import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { PROSE } from "../../domain/prose";

import type { Notices, Project } from "../../../shared/types";

const props = defineProps<{
  project: Project;
  notices: Notices | null;
  /** Opens the place a question is answered in, where the console offers one. */
  answer?: (() => void) | undefined;
}>();

const emit = defineEmits<{ done: [item: string] }>();

const { api, attempt } = useProject();

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));
// The checks being marked done, each spinning on its own button until the change lands.
const marking = ref<string[]>([]);

async function markDone(item: string): Promise<void> {
  if (marking.value.includes(item)) return;
  marking.value = [...marking.value, item];
  try {
    if (await attempt(() => api.checkDone(props.project.id, item))) emit("done", item);
  } finally {
    marking.value = marking.value.filter((one) => one !== item);
  }
}
</script>
