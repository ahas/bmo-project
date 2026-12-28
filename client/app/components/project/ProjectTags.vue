<template>
  <!-- The project's tags (`docs/api.md`, 「Tags」), made, changed and removed by one who manages it. -->
  <div class="flex flex-col gap-6">
    <section class="flex flex-col gap-2" aria-labelledby="project-tags">
      <div class="flex justify-end">
        <h2 id="project-tags" class="sr-only">{{ $t("project.heading.tags") }}</h2>
        <UButton color="neutral" variant="outline" icon="i-material-symbols-add" :label="$t('project.action.new_tag')" @click="editTag(null)" />
      </div>
      <EmptyState v-if="tagsRead === 'failed'" :text="$t('project.message.failed')" />
      <ContentSkeleton v-else-if="tagsRead === 'waiting'" list-class="flex flex-col" :label="$t('project.status.reading')">
        <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><span class="flex min-w-0 flex-1 flex-col items-start gap-1"><SkeletonBar class="h-5 w-16 rounded" /><SkeletonLine width="w-40" /></span></div>
      </ContentSkeleton>
      <EmptyState v-else-if="tags.length === 0" :text="$t('project.message.no_tags')" />
      <ul v-else class="flex flex-col">
        <li v-for="tag in tags" :key="tag.id" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <span class="flex min-w-0 flex-1 flex-col items-start gap-1">
            <TagChip :tag="tag" />
            <span v-if="tag.description" class="text-sm text-muted" :class="PROSE">{{ tag.description }}</span>
          </span>
          <IconButton :label="$t('project.action.edit')" icon="i-material-symbols-edit-outline" @click="editTag(tag)" />
          <IconButton :label="$t('project.action.remove_tag')" icon="i-material-symbols-delete-outline" @click="removeTag(tag)" />
        </li>
      </ul>
      <TagDialog v-model:open="tagging" :project="props.project.id" :tag="tagged" @saved="loadTags" />
    </section>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";
import TagChip from "./TagChip.vue";
import TagDialog from "./TagDialog.vue";

import type { Project, Tag } from "../../../shared/types";

const props = defineProps<{
  project: Project;
  /** Bumped on each read of the project after a change, on which the lists are read again. */
  stamp: number;
}>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const tags = ref<Tag[]>([]);
const tagsRead = ref<"waiting" | "read" | "failed">("waiting");
const tagging = ref(false);
// The tag the dialog changes; none while it makes a new one.
const tagged = ref<Tag | null>(null);

async function loadTags(): Promise<void> {
  try {
    tags.value = (await api.tags(props.project.id)).items;
    tagsRead.value = "read";
  } catch (error) {
    if (tagsRead.value === "waiting") tagsRead.value = "failed";
    failed(error);
  }
}

function editTag(tag: Tag | null): void {
  tagged.value = tag;
  tagging.value = true;
}

async function removeTag(tag: Tag): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.remove_tag"), item: tag.name, effect: t("project.question.remove_tag_effect"), confirm: t("project.action.remove_tag") }))) return;
  if (await attempt(() => api.removeTag(props.project.id, tag.id))) await loadTags();
}

watch(() => props.stamp, loadTags);
onMounted(loadTags);
</script>
