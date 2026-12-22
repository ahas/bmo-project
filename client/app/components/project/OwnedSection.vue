<template>
  <!-- What the project owns in another service beside the shared ones, one section of the settings tab: its default and
       each one by name. -->
  <section class="flex flex-col gap-2" :aria-labelledby="props.id">
    <div class="flex items-center gap-2">
      <h2 :id="props.id" class="min-w-0 flex-1 text-sm font-medium text-highlighted">{{ props.heading }}</h2>
      <UButton v-if="props.editable && props.lent && props.list !== null" color="neutral" variant="outline" icon="i-material-symbols-edit-outline" :label="$t('project.action.edit')" @click="emit('open', null)" />
    </div>
    <EmptyState v-if="props.failed && props.list === null" :text="$t('project.message.owned_failed')" />
    <ContentSkeleton v-else-if="props.list === null" list-class="flex flex-col" :label="$t('project.status.reading')">
      <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><SkeletonLine width="w-40" /></div>
    </ContentSkeleton>
    <template v-else>
      <UFormField :label="props.defaultLabel">
        <ChoiceSelect :model-value="props.list.default?.name ?? ''" :items="choices" :ui="PICKER_LIST" value-key="value" class="w-full" :disabled="!props.editable" @update:model-value="(value: string) => emit('choose', value === '' ? null : value)" />
      </UFormField>
      <EmptyState v-if="rows.length === 0" :text="props.empty" />
      <ul v-else class="flex flex-col">
        <li v-for="row in rows" :key="row.name" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <span class="flex min-w-0 flex-1 flex-col items-start gap-1">
            <span class="flex flex-wrap items-center gap-2">
              <span class="text-highlighted [overflow-wrap:anywhere]">{{ row.name }}</span>
              <UBadge v-if="row.shared" :label="$t('project.label.shared')" size="sm" color="neutral" variant="subtle" />
              <UBadge v-if="row.name === props.list.default?.name" :label="$t('project.label.default_mark')" size="sm" color="primary" variant="subtle" />
            </span>
            <span v-if="row.note" class="text-sm text-muted" :class="PROSE">{{ row.note }}</span>
          </span>
          <template v-if="props.editable">
            <IconButton v-if="props.lent && props.opens" :label="$t(row.shared ? 'project.action.copy' : 'project.action.edit')" :icon="row.shared ? 'i-material-symbols-content-copy-outline' : 'i-material-symbols-edit-outline'" @click="emit('open', row.name)" />
            <IconButton v-if="!row.shared" :label="$t('project.action.delete')" icon="i-material-symbols-delete-outline" @click="emit('remove', row.name)" />
          </template>
        </li>
      </ul>
    </template>
  </section>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";

import { PICKER_LIST } from "../../domain/pickers";
import { PROSE } from "../../domain/prose";

import type { OwnedDefault } from "../../../shared/types";

export interface OwnedRows {
  default: OwnedDefault | null;
  own: { name: string; note?: string }[];
  shared: { name: string; note?: string }[];
}

const props = defineProps<{
  id: string;
  heading: string;
  defaultLabel: string;
  empty: string;
  /** None until the first read lands. */
  list: OwnedRows | null;
  failed: boolean;
  editable: boolean;
  /** Whether a console lends the editor. */
  lent: boolean;
  /** Whether the editor can be opened on one by name. */
  opens?: boolean;
}>();

const emit = defineEmits<{ choose: [name: string | null]; remove: [name: string]; open: [name: string | null] }>();

const { t } = useI18n();

const rows = computed(() => [
  ...(props.list?.own ?? []).map((one) => ({ ...one, shared: false })),
  ...(props.list?.shared ?? []).map((one) => ({ ...one, shared: true }))
]);
const choices = computed(() => [
  { label: t("project.label.shared_default"), value: "" },
  ...rows.value.map((one) => ({ label: one.shared ? `${one.name} · ${t("project.label.shared")}` : one.name, value: one.name }))
]);
</script>
