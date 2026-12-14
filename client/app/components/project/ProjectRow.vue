<template>
  <!-- One project in the list: its face, its name, a line of what it is for, and, on a project the reader does not own,
       their role on it; the one whose room stands beside the list is marked as the current one. -->
  <RouterLink
    :to="`/project/${encodeURIComponent(props.project.id)}`"
    :aria-current="props.chosen ? 'page' : undefined"
    class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2 transition-colors hover:bg-elevated active:bg-accented focus-inset"
    :class="props.chosen ? 'bg-elevated' : ''"
  >
    <UAvatar v-bind="projectFace(props.project)" size="md" class="shrink-0" />
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="truncate text-sm text-highlighted">{{ props.project.name }}</span>
      <span v-if="props.project.description" class="truncate text-sm text-muted">{{ props.project.description }}</span>
    </span>
    <UBadge v-if="props.project.access !== 'owner'" color="neutral" variant="subtle" size="sm" class="shrink-0">{{ $t(`project.permission.${props.project.access}`) }}</UBadge>
  </RouterLink>
</template>

<script setup lang="ts">
import { RouterLink } from "vue-router";

import { projectFace } from "../../domain/pickers";

import type { Project } from "../../../shared/types";

const props = defineProps<{ project: Project; chosen?: boolean }>();
</script>
