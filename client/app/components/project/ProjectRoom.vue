<template>
  <!-- The project's room (`docs/design.md`, 「The console surface」): the console's own page of the room, asked embedded
       so it stands bare beside the project's views (bmo-web's `docs/web.md`, 「A room embedded」), or a line saying the
       room is still being made. The page is handed the project's colour for its header's face. Asked for a way back,
       that page draws a back button and hands its press up. The frame is made anew for another address, so no change of
       it is a step of the history. -->
  <iframe v-if="props.project.room !== null" ref="frame" :key="address" :src="address" :title="$t('project.view.chat')" class="size-full min-h-0 flex-1 border-0" />
  <p v-else class="px-4 py-10 text-center text-sm text-muted">{{ $t("project.message.room_pending") }}</p>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, useTemplateRef } from "vue";

import type { Project } from "../../../shared/types";

/** The message the embedded room's back button posts (bmo-web's `docs/web.md`, 「A room embedded」). */
const ROOM_BACK_MESSAGE = "bmo-room-back";

const props = defineProps<{
  project: Project;
  /** Whether the room is asked for its back button. */
  back?: boolean;
}>();
const emit = defineEmits<{ back: [] }>();

// The console's own page, under the console's base path, which the bundle stands in.
const base = useRuntimeConfig().app.baseURL.replace(/\/+$/, "");
const address = computed(() => `${base}/rooms/${encodeURIComponent(props.project.room ?? "")}?embed=1&color=${props.project.color}${props.back ? "&back=1" : ""}`);

const frame = useTemplateRef<HTMLIFrameElement>("frame");

// Only this screen's own room frame is heard.
function heard(message: MessageEvent<{ kind?: unknown } | null>): void {
  if (message.source === null || message.source !== frame.value?.contentWindow) return;
  if (message.origin === window.location.origin && message.data?.kind === ROOM_BACK_MESSAGE) emit("back");
}

onMounted(() => window.addEventListener("message", heard));
onBeforeUnmount(() => window.removeEventListener("message", heard));
</script>
