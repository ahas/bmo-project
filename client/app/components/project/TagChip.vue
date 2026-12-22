<template>
  <!-- A tag as it stands on a row: its name on its colour, a search's hit marked in colours that read on any of them. -->
  <UBadge size="sm" :class="['max-w-full min-w-0 text-white [&_mark]:bg-white [&_mark]:text-black', COLOR_TONES[props.tag.color]]">
    <SearchText class="truncate" :text="props.tag.name" :query="props.query" />
  </UBadge>
</template>

<script setup lang="ts">
import SearchText from "bmo-ui/app/components/SearchText.vue";

import { COLOR_TONES } from "../../domain/pickers";

import type { Tag } from "../../../shared/types";

const props = withDefaults(defineProps<{ tag: Tag; query?: string }>(), { query: "" });
</script>
