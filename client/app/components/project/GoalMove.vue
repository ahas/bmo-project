<template>
  <!-- The menu that moves a to-do or an issue between the project's goals. The goal it stands under is marked, so the
       menu says where the thing is before it says where it would go. -->
  <UDropdownMenu :items="moves">
    <IconButton :label="$t('project.action.move_goal')" icon="i-material-symbols-drive-file-move-outline" />
  </UDropdownMenu>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import IconButton from "bmo-ui/app/components/IconButton.vue";

import type { Goal } from "../../../shared/types";

const props = defineProps<{ goals: Goal[]; standing: string | null }>();

const emit = defineEmits<{ move: [goal: string | null] }>();

const { t } = useI18n();

const moves = computed(() => [
  { label: t("project.label.goal"), type: "label" as const },
  ...props.goals.map((goal) => ({
    label: goal.title,
    icon: props.standing === goal.id ? "i-material-symbols-check" : undefined,
    onSelect: () => emit("move", goal.id)
  })),
  { type: "separator" as const },
  {
    label: t("project.label.no_goal"),
    icon: props.standing === null ? "i-material-symbols-check" : undefined,
    onSelect: () => emit("move", null)
  }
]);
</script>
