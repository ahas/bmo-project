<template>
  <!-- A tag made or changed (`docs/api.md`, 「Tags」): its name, what it is put on, and the colour it is drawn in. -->
  <SettingsDialog v-model:open="open" :title="$t(props.tag === null ? 'project.action.new_tag' : 'project.action.edit')" :dirty="changes">
    <UFormField :label="$t('project.label.name')" :error="taken ? $t('project.code.duplicate-tag') : undefined" required>
      <UInput v-model="name" class="w-full" :maxlength="40" />
    </UFormField>
    <UFormField :label="$t('project.label.description')" :help="$t('project.hint.tag_description')" :ui="FIELD_HELP">
      <GrowingTextarea v-model="description" class="w-full" :rows="2" :maxlength="500" />
    </UFormField>
    <UFormField :label="$t('project.label.color')" required>
      <div class="flex flex-wrap gap-2" role="radiogroup" :aria-label="$t('project.label.color')">
        <HintTip v-for="tone in TONES" :key="tone" class="inline-flex" :text="$t(`project.color.${tone}`)" press>
          <UButton role="radio" color="neutral" variant="ghost" square :aria-checked="color === tone" :aria-label="$t(`project.color.${tone}`)" @click="color = tone">
            <span class="flex size-6 items-center justify-center rounded-full text-white" :class="COLOR_TONES[tone]">
              <UIcon v-if="color === tone" name="i-material-symbols-check" class="size-4" />
            </span>
          </UButton>
        </HintTip>
      </div>
    </UFormField>

    <template #footer>
      <UButton :label="$t(props.tag === null ? 'project.action.new_tag' : 'common.action.save')" :disabled="!savable" :loading="saving" @click="save" />
    </template>
  </SettingsDialog>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";
import HintTip from "bmo-ui/app/components/HintTip.vue";
import SettingsDialog from "bmo-ui/app/components/SettingsDialog.vue";
import { useOpenedWith } from "bmo-ui/app/domain/form-save";
import { Refusal } from "bmo-ui/app/domain/relay-failure";

import { useProject } from "../../composables/useProject";
import { COLOR_TONES } from "../../domain/pickers";
import { FIELD_HELP } from "../../domain/prose";

import type { ProjectColor, Tag } from "../../../shared/types";

const props = defineProps<{ project: string; tag: Tag | null }>();

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ saved: [] }>();

const { api, failed } = useProject();

const TONES = Object.keys(COLOR_TONES) as ProjectColor[];

const name = ref("");
const description = ref("");
// A new tag has no colour until one is chosen.
const color = ref<ProjectColor | null>(null);
const saving = ref(false);
// Whether the service refused the name as another tag's, said under its field until the name changes.
const taken = ref(false);

const changes = useOpenedWith(() => ({ name: name.value, description: description.value, color: color.value }), { open });

const savable = computed(() => name.value.trim().length > 0 && color.value !== null && changes.dirty.value);

watch(open, (now) => {
  if (!now) return;
  name.value = props.tag?.name ?? "";
  description.value = props.tag?.description ?? "";
  color.value = props.tag?.color ?? null;
  taken.value = false;
});
watch(name, () => (taken.value = false));

async function save(): Promise<void> {
  if (color.value === null) return;
  saving.value = true;
  const body = { name: name.value.trim(), description: description.value.trim(), color: color.value };
  try {
    if (props.tag === null) await api.addTag(props.project, body);
    else await api.changeTag(props.project, props.tag.id, body);
    open.value = false;
    emit("saved");
  } catch (error) {
    if (error instanceof Refusal && error.code === "duplicate-tag") taken.value = true;
    else failed(error);
  } finally {
    saving.value = false;
  }
}
</script>
