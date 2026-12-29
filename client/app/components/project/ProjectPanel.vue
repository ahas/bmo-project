<template>
  <!-- The right panel a screen draws itself where no console lends it the side panel (`docs/design.md`, 「The console
       surface」): the project's tabs in a row that scrolls sideways, each with its count, and the chosen one under
       it, kept built behind the others. Standing in the room's place, it carries its closing button. -->
  <div class="flex h-full min-h-0 flex-col bg-default">
    <div class="flex h-12 shrink-0 items-center gap-1 border-b border-default px-2">
      <UTabs
        v-model="tab"
        :items="items"
        :content="false"
        color="neutral"
        variant="link"
        size="md"
        class="min-w-0 flex-1 self-stretch"
        :ui="{ ...TAB_ROW_UI, trigger: `${TAB_ROW_UI.trigger} px-2` }"
        :aria-label="$t('project.aria.panel')"
      >
        <template #trailing="{ item }">
          <UBadge v-if="item.count" v-bind="COUNT_BADGE" color="primary"><RollingNumber :value="item.count" /></UBadge>
        </template>
      </UTabs>
      <IconButton v-for="act in props.actions" :key="act.label" :label="act.label" :icon="act.icon" @click="act.onSelect()" />
      <IconButton v-if="props.closable" :label="$t('project.action.close_panel')" icon="i-material-symbols-close" @click="emit('close')" />
    </div>

    <KeepAlive>
      <component :is="shown.component" v-if="shown" :key="shown.value" v-bind="shown.props ?? {}" />
    </KeepAlive>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import RollingNumber from "bmo-ui/app/components/RollingNumber.vue";
import { COUNT_BADGE } from "bmo-ui/app/domain/numbers";
import { TAB_ROW_UI } from "bmo-ui/app/domain/tabs";

import type { LentSideTab } from "../../composables/useSidePanel";
import type { LentAction } from "../../composables/useTodoPanel";

const props = defineProps<{
  tabs: LentSideTab[];
  actions: LentAction[];
  closable?: boolean;
}>();

const emit = defineEmits<{ close: [] }>();

const tab = defineModel<string>({ required: true });

const items = computed(() => props.tabs.map((one) => ({ label: one.label, value: one.value, count: one.count ?? 0 })));
const shown = computed(() => props.tabs.find((one) => one.value === tab.value) ?? props.tabs[0] ?? null);
</script>
