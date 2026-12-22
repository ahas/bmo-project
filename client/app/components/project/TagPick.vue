<template>
  <!-- The tags of one entry of the goals view, checked among the project's own (`docs/design.md`, 「Tags」): the whole
       set is handed on once the list closes changed, so checks made one after another are written together. -->
  <HintTip class="inline-flex" tabindex="-1" :text="$t('project.action.tags')" press>
    <ChoiceSelect
      v-model="picked"
      multiple
      :items="choices"
      value-key="value"
      color="neutral"
      variant="ghost"
      trailing
      trailing-icon="i-material-symbols-label-outline"
      :loading="props.busy"
      :disabled="props.busy"
      :content="{ align: 'end' }"
      :ui="TRIGGER"
      :aria-label="$t('project.action.tags')"
      @update:open="follow"
    >
      <template #default><span class="sr-only">{{ $t("project.action.tags") }}</span></template>
      <template #item-leading="{ item }"><span class="size-3 shrink-0 self-center rounded-full" :class="COLOR_TONES[(item as Choice).color]" /></template>
    </ChoiceSelect>
  </HintTip>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import HintTip from "bmo-ui/app/components/HintTip.vue";

import { COLOR_TONES } from "../../domain/pickers";

import type { ProjectColor, Tag } from "../../../shared/types";

interface Choice {
  value: string;
  label: string;
  color: ProjectColor;
}

const props = defineProps<{ tags: Tag[]; chosen: string[]; busy?: boolean }>();

const emit = defineEmits<{ pick: [tags: string[]] }>();

// A square button of the row's other keys, the list wider than it.
const TRIGGER = {
  base: "size-8 justify-center p-0",
  trailing: "inset-0 justify-center p-0",
  trailingIcon: "size-5 text-default",
  content: "w-56"
};

const choices = computed<Choice[]>(() => props.tags.map((tag) => ({ value: tag.id, label: tag.name, color: tag.color })));
const picked = ref<string[]>([...props.chosen]);

function follow(open: boolean): void {
  if (open) picked.value = [...props.chosen];
  else if (picked.value.length !== props.chosen.length || picked.value.some((id) => !props.chosen.includes(id))) emit("pick", [...picked.value]);
}
</script>
