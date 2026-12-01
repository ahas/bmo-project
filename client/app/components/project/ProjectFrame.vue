<template>
  <!-- The frame every project view stands in (`docs/design.md`, 「The console surface」): the console's title bar
       where it offers one, the unit's own otherwise, then the view's own row — the way back where the view was gone
       into, what the view names, and at its right end the refresh key and the view's actions. -->
  <UDashboardPanel :id="props.id" :ui="{ body: 'p-0 sm:p-0 gap-0 sm:gap-0 overflow-y-hidden [&>*]:max-w-none' }">
    <template v-if="!consoleBar" #header>
      <UDashboardNavbar :title="$t('project.title')" icon="i-material-symbols-folder-managed-outline" :toggle="false" />
    </template>

    <template #body>
      <ToolBar :label="$t('project.aria.toolbar')">
        <div v-if="props.back">
          <IconButton :label="$t('project.action.back')" icon="i-material-symbols-arrow-back" :to="props.back" />
        </div>

        <div class="min-w-0">
          <span class="block truncate font-medium text-highlighted">{{ props.heading }}</span>
        </div>

        <div class="ms-auto">
          <IconButton :label="$t('common.action.refresh')" icon="i-material-symbols-refresh" :loading="props.refreshing" @click="emit('refresh')" />
        </div>

        <slot name="actions" />
      </ToolBar>

      <slot name="body" />
    </template>
  </UDashboardPanel>
</template>

<script setup lang="ts">
import { inject } from "vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import ToolBar from "bmo-ui/app/components/ToolBar.vue";

import type { RouteLocationRaw } from "vue-router";

interface Props {
  /** The panel's own id, which the console's frame keys the screen by. */
  id: string;
  heading: string;
  back?: RouteLocationRaw | null;
  refreshing?: boolean;
}

const props = withDefaults(defineProps<Props>(), { back: null, refreshing: false });

const emit = defineEmits<{ refresh: [] }>();

// Whether a console draws its title bar over the screen, under the key bmo-ui's bundle contract names.
const consoleBar = inject<object | null>("bmo-console-title-bar", null) !== null;
</script>
