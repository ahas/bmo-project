<template>
  <!-- The picker over the deployment's sources (`docs/design.md`, 「The console surface」): what kind of thing to link,
       chosen by its own words and icon; the reader's things of that kind, found as the words are typed; and, where
       the reader wants them, the section it stands in and a note on why. -->
  <SettingsDialog v-model:open="open" :title="$t('project.title_link')" :dirty="changes">
    <p v-if="sources.length === 0" class="text-sm text-muted">{{ $t("project.message.no_sources") }}</p>

    <template v-else>
      <UFormField :label="$t('project.label.source')">
        <div class="flex flex-wrap gap-2" role="radiogroup" :aria-label="$t('project.label.source')">
          <UButton
            v-for="kind in kinds"
            :key="kind.value"
            role="radio"
            :aria-checked="kindKey === kind.value"
            :color="kindKey === kind.value ? 'primary' : 'neutral'"
            :variant="kindKey === kind.value ? 'soft' : 'outline'"
            :icon="kind.icon"
            :label="kind.label"
            @click="kindKey = kind.value"
          />
        </div>
      </UFormField>

      <UFormField :label="$t('project.label.thing')" required>
        <ChoiceSelect
          :key="kindKey"
          v-model="pickedRef"
          :items="firstFound"
          :find="find"
          value-key="value"
          :placeholder="$t('project.placeholder.thing')"
          :aria-label="$t('project.label.thing')"
          class="w-full"
        />
      </UFormField>

      <UFormField v-if="props.sections.length" :label="$t('project.label.section')">
        <ChoiceSelect v-model="section" :items="sectionItems" value-key="value" class="w-full" />
      </UFormField>

      <UFormField :label="$t('project.label.why')">
        <UInput v-model="why" class="w-full" :maxlength="500" :placeholder="$t('project.placeholder.why')" />
      </UFormField>
    </template>

    <template #footer>
      <UButton :label="$t('project.action.link')" :disabled="pickedRef === ''" :loading="saving" @click="link" />
    </template>
  </SettingsDialog>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import SettingsDialog from "bmo-ui/app/components/SettingsDialog.vue";
import { useOpenedWith } from "bmo-ui/app/domain/form-save";

import { useProject } from "../../composables/useProject";
import { kindIcon, kindLabel } from "../../domain/kinds";

import type { SelectMenuItem } from "@nuxt/ui";
import type { Project, Section, Source } from "../../../shared/types";

const props = defineProps<{ project: Project; sections: Section[] }>();

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ linked: [] }>();

const { t, te } = useI18n();
const { api, failed } = useProject();

// A section's item takes no empty value, so this word stands for none.
const NONE = "none";

const sources = ref<Source[]>([]);
const kindKey = ref("");
const section = ref(NONE);
const firstFound = ref<SelectMenuItem[]>([]);
const pickedRef = ref("");
const why = ref("");
const saving = ref(false);
const changes = useOpenedWith(() => ({ kind: kindKey.value, section: section.value, picked: pickedRef.value, why: why.value }), { open });

const kinds = computed(() =>
  sources.value.flatMap((source) =>
    source.kinds.map((kind) => ({ value: `${source.name}/${kind}`, label: kindLabel(t, te, source.name, kind), icon: kindIcon(kind) }))
  )
);
const sectionItems = computed(() => [{ label: t("project.label.no_section"), value: NONE }, ...props.sections.map((standing) => ({ label: standing.name, value: standing.id }))]);

function chosen(): [string, string] | null {
  const [source, kind] = kindKey.value.split("/");
  return source && kind ? [source, kind] : null;
}

async function find(words: string): Promise<SelectMenuItem[]> {
  const kind = chosen();
  if (kind === null) return [];
  const found = (await api.find(kind[0], kind[1], words)).items;
  return found.map((thing) => ({ value: thing.ref, label: thing.title, description: thing.summary }));
}

watch(kindKey, async () => {
  pickedRef.value = "";
  firstFound.value = [];
  try {
    firstFound.value = await find("");
  } catch (error) {
    failed(error);
  }
});

watch(open, async (now) => {
  if (!now) return;
  pickedRef.value = "";
  why.value = "";
  section.value = NONE;
  try {
    sources.value = (await api.sources()).items;
    kindKey.value = kinds.value[0]?.value ?? "";
  } catch (error) {
    failed(error);
  }
});

async function link(): Promise<void> {
  const kind = chosen();
  if (kind === null || pickedRef.value === "") return;
  saving.value = true;
  try {
    await api.link(props.project.id, { source: kind[0], kind: kind[1], ref: pickedRef.value, why: why.value, section: section.value === NONE ? null : section.value });
    open.value = false;
    emit("linked");
  } catch (error) {
    failed(error);
  } finally {
    saving.value = false;
  }
}
</script>
