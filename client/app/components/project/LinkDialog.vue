<template>
  <!-- The picker over the deployment's sources (`docs/design.md`, 「The console surface」): what kind of thing to link,
       chosen by its own words and icon; the reader's things of that kind, found as the words are typed; and, where
       the reader wants them, the section it stands in and a note on why. A kind whose service refuses the reader or
       never answers is named under the kinds, in the words that tell the two apart, and the picker stands open for
       another kind to be chosen. A kind that stands in a tab of its own is not offered here. -->
  <SettingsDialog v-model:open="open" :title="$t('project.title_link')" :dirty="changes">
    <EmptyState v-if="kinds.length === 0" :text="$t('project.message.no_sources')" />

    <template v-else>
      <UFormField :label="$t('project.label.source')" :ui="FIELD_HELP">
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
        <!-- The notice is this field's own answer under its control, so it stands where every other dialog's
             words under a control stand: the library's help slot, at its distance. -->
        <template v-if="broken !== null" #help>
          <div role="alert" class="flex flex-col gap-1 text-sm">
            <p class="text-error">
              {{ $t(broken.answered ? "project.message.source_refused" : "project.message.source_unreachable", { service: sourceLabel(sources, locale, broken.service) }) }}
            </p>
            <p>{{ $t("project.message.pick_another") }}</p>
          </div>
        </template>
      </UFormField>

      <UFormField :label="$t('project.label.thing')" required>
        <ChoiceSelect
          :key="kindKey"
          v-model="pickedRef"
          :items="firstFound"
          :find="find"
          :ui="PICKER_LIST"
          value-key="value"
          :placeholder="$t('project.placeholder.thing')"
          :aria-label="$t('project.label.thing')"
          class="w-full"
        />
      </UFormField>

      <UFormField v-if="props.sections.length" :label="$t('project.label.section')">
        <ChoiceSelect v-model="section" :items="sectionItems" :ui="PICKER_LIST" value-key="value" class="w-full" />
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
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import SettingsDialog from "bmo-ui/app/components/SettingsDialog.vue";
import { useOpenedWith } from "bmo-ui/app/domain/form-save";
import { Refusal } from "bmo-ui/app/domain/relay-failure";

import { useProject } from "../../composables/useProject";
import { kindLabel, sourceLabel } from "../../domain/kinds";
import { PICKER_LIST } from "../../domain/pickers";
import { FIELD_HELP } from "../../domain/prose";

import type { SelectMenuItem } from "@nuxt/ui";
import type { Project, Section, Source } from "../../../shared/types";

const props = defineProps<{ project: Project; sections: Section[] }>();

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ linked: [] }>();

const { t, locale } = useI18n();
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
// The service whose search did not come off, and whether it answered at all: one that answered and refused the
// reader is told apart from one that never answered (`docs/design.md`, 「Sources」). The picker stands either way,
// naming the service under the kinds so the reader can choose another.
const broken = ref<{ service: string; answered: boolean } | null>(null);
const changes = useOpenedWith(() => ({ kind: kindKey.value, section: section.value, picked: pickedRef.value, why: why.value }), { open });

const kinds = computed(() =>
  sources.value.flatMap((source) =>
    source.kinds
      .filter((kind) => !kind.tab)
      .map((kind) => ({ value: `${source.name}/${kind.kind}`, label: kindLabel(sources.value, locale.value, source.name, kind.kind), icon: kind.icon }))
  )
);
const sectionItems = computed(() => [{ label: t("project.label.no_section"), value: NONE }, ...props.sections.map((standing) => ({ label: standing.name, value: standing.id }))]);

function chosen(): [string, string] | null {
  const [source, kind] = kindKey.value.split("/");
  return source && kind ? [source, kind] : null;
}

// The chosen kind's things, as its service finds them. A service that does not come off is remembered as the
// notice under the kinds, in the words that say whether it refused the reader or never answered, and the search
// still fails on to the list, which says it found nothing rather than showing things it was not given.
async function find(words: string): Promise<SelectMenuItem[]> {
  const kind = chosen();
  if (kind === null) return [];
  broken.value = null;
  try {
    const found = (await api.find(kind[0], kind[1], words)).items;
    return found.map((thing) => ({ value: thing.ref, label: thing.title, description: thing.summary }));
  } catch (error) {
    broken.value = { service: kind[0], answered: !(error instanceof Refusal) || error.code !== "unreachable" };
    throw error;
  }
}

watch(kindKey, async () => {
  pickedRef.value = "";
  firstFound.value = [];
  try {
    firstFound.value = await find("");
  } catch {
    // The notice under the kinds names the service; the picker stands, and another kind may be chosen.
  }
});

watch(open, async (now) => {
  if (!now) return;
  pickedRef.value = "";
  why.value = "";
  section.value = NONE;
  broken.value = null;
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
