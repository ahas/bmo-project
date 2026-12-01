<template>
  <!-- The project's room (`docs/design.md`, 「The console surface」): the console's own page of the room, asked embedded
       so it stands bare beside the project's views (bmo-web's `docs/web.md`, 「A room embedded」), or a line saying the
       room is still being made. -->
  <iframe v-if="props.project.room !== null" :key="props.project.room" :src="address" :title="$t('project.view.chat')" class="size-full min-h-0 flex-1 border-0" />
  <p v-else class="px-4 py-10 text-center text-sm text-muted">{{ $t("project.message.room_pending") }}</p>
</template>

<script setup lang="ts">
import { computed } from "vue";

import type { Project } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

// The console's own page, under the console's base path, which the bundle stands in.
const base = useRuntimeConfig().app.baseURL.replace(/\/+$/, "");
const address = computed(() => `${base}/rooms/${encodeURIComponent(props.project.room ?? "")}?embed=1`);
</script>
