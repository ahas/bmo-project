<template>
  <!-- The things the project links of one kind that stands in a tab of its own (`docs/design.md`, 「The console
       surface」). Under a console's side panel a thing opens in that panel, marked so for the console (bmo-web's
       `docs/web.md`, 「The side panel」), and a line says a share page a link in the room opened is read here too; else
       each opens where its source said. -->
  <div class="flex flex-col">
    <p v-if="props.shares" class="border-b border-default px-4 py-2 text-sm text-muted" :class="PROSE">{{ $t("project.hint.shares") }}</p>

    <div v-if="!read" class="p-4">
      <ContentSkeleton :rows="2" list-class="flex flex-col gap-2" :label="$t('project.status.loading')">
        <SkeletonLine width="w-56" />
      </ContentSkeleton>
    </div>

    <EmptyState v-else-if="held.length === 0" class="px-4 py-10" :text="$t('project.message.no_items')" />

    <ul v-else class="flex flex-col">
      <li v-for="item in held" :key="item.id" class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2" data-kind-item>
        <UIcon :name="item.resolved?.icon || props.tab.kind.icon" class="size-5 shrink-0 text-muted" />
        <span class="flex min-w-0 flex-1 flex-col">
          <ULink v-if="item.resolved?.state === 'ok' && item.resolved.path" raw :to="item.resolved.path" :data-opens-side="props.beside ? '' : undefined" class="truncate text-sm text-highlighted underline-offset-2 hover:text-primary hover:underline active:text-primary">{{ item.resolved.title }}</ULink>
          <span v-else class="truncate text-sm text-muted">{{ $t(`project.item.${item.resolved?.state ?? "unreachable"}`) }}</span>
          <span v-if="item.why || item.resolved?.summary" class="truncate text-sm text-muted">{{ item.why || item.resolved?.summary }}</span>
        </span>
      </li>
    </ul>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";

import { useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";

import type { Item, Project } from "../../../shared/types";
import type { KindTab } from "../../domain/views";

const props = defineProps<{
  project: Project;
  tab: KindTab;
  /** Whether a share page a link opened is read in this tab. */
  shares?: boolean;
  /** Whether this tab stands in the console's side panel, where the things listed here open. */
  beside?: boolean;
}>();

const { api, failed } = useProject();

const read = ref(false);
const items = ref<Item[]>([]);
const held = computed(() => items.value.filter((item) => item.source === props.tab.source && item.kind === props.tab.kind.kind));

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
