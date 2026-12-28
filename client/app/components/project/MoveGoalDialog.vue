<template>
  <!-- The goal an item moves to (`docs/api.md`, 「The TODO queue」): the one it stands under is marked, and a press
       on another moves it there. -->
  <UModal v-model:open="open" :title="$t('project.action.move_goal')" :description="$t('project.label.goal')" :ui="{ description: 'sr-only' }">
    <template #body>
      <ul class="flex flex-col gap-1">
        <li v-for="choice in choices" :key="choice.value ?? ''">
          <UButton
            color="neutral"
            variant="ghost"
            class="w-full justify-start text-start"
            :label="choice.label"
            :trailing-icon="choice.value === props.standing ? 'i-material-symbols-check' : undefined"
            :aria-current="choice.value === props.standing ? 'true' : undefined"
            @click="choose(choice.value)"
          />
        </li>
      </ul>
    </template>
  </UModal>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";

import type { Goal } from "../../../shared/types";

const props = defineProps<{ goals: Goal[]; standing: string | null }>();

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ move: [goal: string | null] }>();

const { t } = useI18n();

const choices = computed(() => [
  ...props.goals.map((goal) => ({ value: goal.id as string | null, label: goal.title })),
  { value: null, label: t("project.label.no_goal") }
]);

function choose(goal: string | null): void {
  open.value = false;
  if (goal !== props.standing) emit("move", goal);
}
</script>
