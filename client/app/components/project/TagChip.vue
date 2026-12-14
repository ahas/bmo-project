<template>
  <!-- A tag as it stands on a row: its name on its colour. -->
  <UBadge size="sm" :class="['max-w-full min-w-0', TAG_TONES[props.tag.color]]" :label="props.tag.name" />
</template>

<script setup lang="ts">
import { TAG_TONES } from "../../domain/pickers";

import type { Tag } from "../../../shared/types";

const props = defineProps<{ tag: Tag }>();
</script>
