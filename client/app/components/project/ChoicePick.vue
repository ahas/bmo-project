<template>
  <!-- One value chosen from what the service offers of a kind (`docs/api.md`, 「Choices」): the first page stands as
       the list opens, and the words typed are searched on the service. -->
  <ChoiceSelect
    v-model="value"
    :items="first"
    :find="find"
    value-key="value"
    label-key="label"
    description-key="description"
    :placeholder="props.placeholder"
    :aria-label="props.ariaLabel"
    :empty="props.empty"
    :disabled="props.disabled"
    class="w-full"
  />
</template>

<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";

import { useProject } from "../../composables/useProject";

import type { SelectMenuItem } from "@nuxt/ui";
import type { Choice, ChoiceKind } from "../../../shared/types";

interface Props {
  kind: ChoiceKind;
  /** Narrows the models and agents offered to one role's. */
  role?: string;
  /** Values the screen leaves out, such as those already in the project. */
  without?: string[];
  placeholder?: string;
  ariaLabel?: string;
  empty?: string;
  disabled?: boolean;
  /** The words of a choice of nothing, listed first, for a pick that may be left empty. */
  none?: string;
}

const props = withDefaults(defineProps<Props>(), { role: undefined, without: () => [], placeholder: undefined, ariaLabel: undefined, empty: undefined, disabled: false, none: undefined });

const value = defineModel<string>({ default: "" });

const { api, failed } = useProject();

const first = ref<SelectMenuItem[]>([]);

function offered(choices: Choice[]): SelectMenuItem[] {
  const listed = choices.filter((choice) => !props.without.includes(choice.value)).map((choice) => ({ value: choice.value, label: choice.label, description: choice.description ?? undefined }));
  return props.none === undefined ? listed : [{ value: "", label: props.none }, ...listed];
}

async function find(words: string): Promise<SelectMenuItem[]> {
  return offered((await api.choices(props.kind, words, props.role)).items);
}

async function load(): Promise<void> {
  try {
    first.value = await find("");
  } catch (error) {
    failed(error);
  }
}

onMounted(load);
watch(() => [props.kind, props.role, props.without.join("\n")], load);
</script>
