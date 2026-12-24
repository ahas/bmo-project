<template>
  <!-- A setting that may be set apart from the supervisor's: which of the two it stands as beside its label, and
       while it is set apart the press back beside its control. A `list` of controls stands as a group, since a
       form field hands its one id to every control under it. -->
  <component :is="props.list ? 'div' : UFormField" v-bind="field">
    <div v-if="props.list" class="flex justify-between gap-2 text-sm">
      <span class="font-medium text-default">{{ props.label }}</span>
      <span class="text-muted">{{ state }}</span>
    </div>
    <div class="flex items-start gap-2">
      <div class="min-w-0 flex-1">
        <slot />
      </div>
      <IconButton v-if="props.own" size="sm" icon="i-material-symbols-restart-alt" :label="$t('project.action.follow_supervisor')" :data-follow="props.field" @click="emit('follow')" />
    </div>
  </component>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import UFormField from "@nuxt/ui/components/FormField.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";

import { FIELD_HELP } from "../../domain/prose";

const props = defineProps<{ field: string; label: string; own: boolean; help?: string; list?: boolean }>();

const emit = defineEmits<{ follow: [] }>();

const { t } = useI18n();

const state = computed(() => t(props.own ? "project.status.own_here" : "project.status.follows"));
const field = computed(() => (props.list ? { role: "group", "aria-label": props.label } : { label: props.label, hint: state.value, help: props.help, ui: FIELD_HELP }));
</script>
