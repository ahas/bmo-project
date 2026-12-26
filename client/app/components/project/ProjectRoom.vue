<template>
  <!-- The project's room (`docs/design.md`, 「The console surface」): the console's own page of the room, asked embedded
       so it stands bare beside the project's views (bmo-web's `docs/web.md`, 「A room embedded」), or a line saying the
       room is still being made. The page is handed the project's colour for its header's face. Asked for a way back,
       that page draws a back button and hands its press up. The frame is kept for another address: the page in it is told
       to go there in place once it has said it listens, so the console is not loaded again, and no change of the address
       is a step of the history. A message the screen was asked for rides on one move and
       is then given up, so a page loaded anew later is not taken back to it. -->
  <iframe v-if="props.project.room !== null" ref="frame" :src="src" :title="$t('project.view.chat')" class="size-full min-h-0 flex-1 border-0" />
  <p v-else class="px-4 py-10 text-center text-sm text-muted">{{ $t("project.message.room_pending") }}</p>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from "vue";

import { roomAddress } from "../../domain/room-frame";

import type { RoomTarget } from "../../domain/room-frame";
import type { Project } from "../../../shared/types";

/** The message the embedded room's back button posts (bmo-web's `docs/web.md`, 「A room embedded」). */
const ROOM_BACK_MESSAGE = "bmo-room-back";
/** The message that moves the embedded page to another address, and the one it says it takes such a move with (the
 *  same section). */
const EMBED_GO_MESSAGE = "bmo-embed-go";
const EMBED_READY_MESSAGE = "bmo-embed-ready";

const props = defineProps<{
  project: Project;
  /** Whether the room is asked for its back button. */
  back?: boolean;
  /** A message a project's room is to be gone to. */
  target: RoomTarget | null;
}>();
const emit = defineEmits<{ back: []; went: [] }>();

// The console's own page, under the console's base path, which the bundle stands in.
const base = useRuntimeConfig().app.baseURL.replace(/\/+$/, "");
const at = computed(() => (props.target?.project === props.project.id ? props.target.at : null));
const addressOf = (message: string | null): string => roomAddress(base, props.project.room ?? "", props.project.color, props.back === true, message);
const address = computed(() => addressOf(null));

const frame = useTemplateRef<HTMLIFrameElement>("frame");
// The address the frame is made with, and whether its page has said it takes a move.
const src = ref(addressOf(at.value));
let listening = false;

function move(): void {
  const page = frame.value?.contentWindow;
  if (!page) return;
  page.postMessage({ kind: EMBED_GO_MESSAGE, path: addressOf(at.value).slice(base.length) }, window.location.origin);
  if (at.value !== null) emit("went");
}

watch([address, at], ([next, message], [was]) => {
  // A message given up is no move: a page still opening would lose the one it was just handed.
  if (next === was && message === null) return;
  const page = props.project.room === null ? null : frame.value?.contentWindow;
  if (!page) {
    listening = false;
    src.value = addressOf(message);
  } else if (listening) move();
  // A page not yet listening is loaded anew at the address, in place of its own so no step of the history is added.
  else page.location.replace(addressOf(message));
});

// Only this screen's own room frame is heard.
function heard(message: MessageEvent<{ kind?: unknown } | null>): void {
  if (message.source === null || message.source !== frame.value?.contentWindow) return;
  if (message.origin !== window.location.origin) return;
  if (message.data?.kind === ROOM_BACK_MESSAGE) emit("back");
  else if (message.data?.kind === EMBED_READY_MESSAGE) {
    listening = true;
    // Said again by a page loaded anew, which is then moved to where the screen stands now.
    move();
  }
}

onMounted(() => window.addEventListener("message", heard));
onBeforeUnmount(() => window.removeEventListener("message", heard));
</script>
