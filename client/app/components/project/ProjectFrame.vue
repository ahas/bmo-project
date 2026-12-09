<template>
  <!-- The frame every project view stands in (`docs/design.md`, 「The console surface」): the console's title bar
       where it offers one, the unit's own otherwise. The view draws its own heads inside the body — its list's head
       and the room's — so no row of the screen's own stands above them. -->
  <UDashboardPanel :id="props.id" :ui="{ body: 'p-0 sm:p-0 gap-0 sm:gap-0 overflow-y-hidden [&>*]:max-w-none' }">
    <template v-if="!consoleBar" #header>
      <UDashboardNavbar :title="$t('project.title')" icon="i-material-symbols-folder-managed-outline" :toggle="false" />
    </template>

    <template #body>
      <slot name="body" />
    </template>
  </UDashboardPanel>
</template>

<script setup lang="ts">
import { inject } from "vue";

interface Props {
  /** The panel's own id, which the console's frame keys the screen by. */
  id: string;
}

const props = defineProps<Props>();

// Whether a console draws its title bar over the screen, under the key bmo-ui's bundle contract names.
const consoleBar = inject<object | null>("bmo-console-title-bar", null) !== null;
</script>