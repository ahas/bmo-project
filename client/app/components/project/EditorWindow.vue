<template>
  <!-- The window a lent editor stands in: the whole screen on a phone, a large one elsewhere. Closing it over a draft
       not saved asks first. -->
  <UModal
    :open="open"
    :title="props.title"
    :ui="{ content: 'flex h-[90dvh] w-[calc(100vw-2rem)] max-w-6xl flex-col max-sm:h-dvh max-sm:max-h-dvh max-sm:w-screen max-sm:max-w-none max-sm:rounded-none', body: 'flex min-h-0 flex-1 flex-col overflow-y-auto p-0 sm:p-0' }"
    @update:open="(standing: boolean) => (standing ? (open = true) : void guard.leave())"
  >
    <template #close="{ ui }">
      <ShellClose :class="ui.close()" />
    </template>
    <template #body>
      <slot />
    </template>
  </UModal>
</template>

<script setup lang="ts">
import { useI18n } from "vue-i18n";
import ShellClose from "bmo-ui/app/components/ShellClose.vue";
import { useCloseGuard } from "bmo-ui/app/domain/form-save";

const props = defineProps<{ title: string; dirty?: boolean }>();
const open = defineModel<boolean>("open", { default: false });
const { t } = useI18n();

const guard = useCloseGuard(open, () => props.dirty, t);
</script>
