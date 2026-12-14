<template>
  <!-- The project's documents (`docs/design.md`, 「The console surface」): the items it links whose kind is a
       document. Under a console's side panel a document opens in that panel, marked so for the console (bmo-web's
       `docs/web.md`, 「The side panel」), and a line says a share page a link in the room opened is read here too; else
       each opens where its source said. -->
  <div class="flex flex-col">
    <p v-if="props.shares" class="border-b border-default px-4 py-2 text-sm text-muted" :class="PROSE">{{ $t("project.hint.artifacts") }}</p>

    <div v-if="!read" class="p-4">
      <ContentSkeleton :rows="2" list-class="flex flex-col gap-2" :label="$t('project.status.loading')">
        <SkeletonLine size="base" width="w-56" />
      </ContentSkeleton>
    </div>

    <p v-else-if="documents.length === 0" class="px-4 py-10 text-center text-sm text-muted" :class="PROSE">{{ $t("project.message.no_artifacts") }}</p>

    <ul v-else class="flex flex-col">
      <li v-for="item in documents" :key="item.id" class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2" data-artifact>
        <UIcon :name="item.resolved?.icon || kindIcon(item.kind)" class="size-5 shrink-0 text-muted" />
        <span class="flex min-w-0 flex-1 flex-col">
          <ULink v-if="item.resolved?.state === 'ok' && item.resolved.path" raw :to="item.resolved.path" :data-opens-side="props.shares ? '' : undefined" class="truncate text-highlighted underline-offset-2 hover:text-primary hover:underline active:text-primary">{{ item.resolved.title }}</ULink>
          <span v-else class="truncate text-muted">{{ $t(`project.item.${item.resolved?.state ?? "unreachable"}`) }}</span>
          <span v-if="item.why || item.resolved?.summary" class="truncate text-sm text-muted">{{ item.why || item.resolved?.summary }}</span>
        </span>
      </li>
    </ul>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";

import { useProject } from "../../composables/useProject";
import { kindIcon } from "../../domain/kinds";
import { PROSE } from "../../domain/prose";

import type { Item, Project } from "../../../shared/types";

/** The kind a source names its documents by (`docs/api.md`, 「The source contract」). */
const DOCUMENT_KIND = "artifact";

const props = defineProps<{
  project: Project;
  /** Whether this tab stands in the console's side panel, which reads share pages and the documents listed here. */
  shares?: boolean;
}>();

const { api, failed } = useProject();

const read = ref(false);
const items = ref<Item[]>([]);
const documents = computed(() => items.value.filter((item) => item.kind === DOCUMENT_KIND));

async function load(): Promise<void> {
  try {
    items.value = (await api.open(props.project.id)).items;
  } catch (error) {
    failed(error);
  } finally {
    read.value = true;
  }
}

onMounted(load);
</script>
