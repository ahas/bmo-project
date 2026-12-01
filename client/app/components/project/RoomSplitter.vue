<template>
  <!-- The edge between the project's room and its views: dragged by a pointer, or moved with the arrow keys once
       it has focus. While a drag runs, the room's frame takes no pointer, so the drag is not lost over it. -->
  <div
    role="separator"
    aria-orientation="vertical"
    tabindex="0"
    :aria-label="$t('project.aria.room_width')"
    :aria-valuenow="props.width"
    :aria-valuemin="props.min"
    :aria-valuemax="props.max"
    class="focus-inset relative z-10 -mx-1.5 flex w-3 shrink-0 cursor-col-resize touch-none justify-center after:h-full after:w-px after:bg-(--ui-border) hover:after:w-0.5 hover:after:bg-primary"
    :class="dragging ? 'after:w-0.5 after:bg-primary' : ''"
    @pointerdown.prevent="start"
    @keydown.left.prevent="emit('update:width', clamp(props.width - STEP_PX))"
    @keydown.right.prevent="emit('update:width', clamp(props.width + STEP_PX))"
  />
</template>

<script setup lang="ts">
import { ref } from "vue";

const props = defineProps<{ width: number; min: number; max: number }>();
const emit = defineEmits<{ "update:width": [width: number]; dragging: [on: boolean] }>();

// How far one arrow key moves the edge.
const STEP_PX = 32;

const dragging = ref(false);

function clamp(width: number): number {
  return Math.round(Math.min(props.max, Math.max(props.min, width)));
}

function start(event: PointerEvent): void {
  const handle = event.currentTarget as HTMLElement;
  const from = event.clientX;
  const was = props.width;
  handle.setPointerCapture(event.pointerId);
  dragging.value = true;
  emit("dragging", true);
  const move = (next: PointerEvent): void => emit("update:width", clamp(was + next.clientX - from));
  const end = (): void => {
    dragging.value = false;
    emit("dragging", false);
    handle.removeEventListener("pointermove", move);
    handle.removeEventListener("pointerup", end);
    handle.removeEventListener("pointercancel", end);
  };
  handle.addEventListener("pointermove", move);
  handle.addEventListener("pointerup", end);
  handle.addEventListener("pointercancel", end);
}
</script>
