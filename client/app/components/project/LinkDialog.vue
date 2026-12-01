<template>
  <!-- The picker over the deployment's sources (`docs/design.md`, 「The console surface」): a source and a kind, a
       few words, what the source finds of the reader's things, and a pick that links it with a line of why. -->
  <SettingsDialog v-model:open="open" :title="$t('project.title_link')" :dirty="changes">
    <p v-if="sources.length === 0" class="text-sm text-muted">{{ $t("project.message.no_sources") }}</p>

    <template v-else>
      <div class="grid gap-4 sm:grid-cols-2">
        <UFormField :label="$t('project.label.source')">
          <ChoiceSelect v-model="kindKey" :items="kindItems" value-key="value" class="w-full" />
        </UFormField>
        <UFormField :label="$t('project.label.section')">
          <ChoiceSelect v-model="section" :items="sectionItems" value-key="value" class="w-full" />
        </UFormField>
      </div>

      <form class="flex gap-2" @submit.prevent="find">
        <UInput v-model="words" class="min-w-0 flex-1" :placeholder="$t('common.placeholder.search')" :aria-label="$t('common.placeholder.search')" />
        <UButton type="submit" color="neutral" variant="outline" icon="i-material-symbols-search" :label="$t('project.action.find')" :loading="finding" />
      </form>

      <ul v-if="found.length" class="flex max-h-64 flex-col overflow-y-auto rounded border border-default">
        <li v-for="thing in found" :key="thing.ref">
          <button
            type="button"
            class="flex min-h-12 w-full flex-col items-start px-3 py-2 text-start transition-colors hover:bg-elevated focus-inset"
            :class="picked?.ref === thing.ref ? 'bg-accented' : ''"
            :aria-pressed="picked?.ref === thing.ref"
            @click="picked = thing"
          >
            <span class="truncate text-highlighted">{{ thing.title }}</span>
            <span v-if="thing.summary" class="truncate text-sm text-muted">{{ thing.summary }}</span>
          </button>
        </li>
      </ul>
      <p v-else-if="searched" class="text-sm text-muted">{{ $t("common.status.no_match") }}</p>

      <UFormField :label="$t('project.label.why')">
        <UInput v-model="why" class="w-full" :maxlength="500" />
      </UFormField>
    </template>

    <template #footer>
      <UButton :label="$t('project.action.link')" :disabled="picked === null" :loading="saving" @click="link" />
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

import type { Found, Project, Section, Source } from "../../../shared/types";

const props = defineProps<{ project: Project; sections: Section[] }>();

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ linked: [] }>();

const { t } = useI18n();
const { api, failed } = useProject();

// A section's item takes no empty value, so this word stands for none.
const NONE = "none";

const sources = ref<Source[]>([]);
const kindKey = ref("");
const section = ref(NONE);
const words = ref("");
const found = ref<Found[]>([]);
const picked = ref<Found | null>(null);
const why = ref("");
const finding = ref(false);
const searched = ref(false);
const saving = ref(false);
const changes = useOpenedWith(() => ({ kind: kindKey.value, section: section.value, picked: picked.value?.ref ?? null, why: why.value }), { open });

const kindItems = computed(() => sources.value.flatMap((source) => source.kinds.map((kind) => ({ label: `${source.name} · ${kind}`, value: `${source.name}/${kind}` }))));
const sectionItems = computed(() => [{ label: t("project.label.no_section"), value: NONE }, ...props.sections.map((standing) => ({ label: standing.name, value: standing.id }))]);

watch(open, async (now) => {
  if (!now) return;
  found.value = [];
  picked.value = null;
  why.value = "";
  words.value = "";
  searched.value = false;
  try {
    sources.value = (await api.sources()).items;
    kindKey.value = kindItems.value[0]?.value ?? "";
  } catch (error) {
    failed(error);
  }
});

async function find(): Promise<void> {
  const [source, kind] = kindKey.value.split("/");
  if (!source || !kind) return;
  finding.value = true;
  try {
    found.value = (await api.find(source, kind, words.value)).items;
    picked.value = null;
    searched.value = true;
  } catch (error) {
    failed(error);
  } finally {
    finding.value = false;
  }
}

async function link(): Promise<void> {
  const [source, kind] = kindKey.value.split("/");
  if (!source || !kind || picked.value === null) return;
  saving.value = true;
  try {
    await api.link(props.project.id, { source, kind, ref: picked.value.ref, why: why.value, section: section.value === NONE ? null : section.value });
    open.value = false;
    emit("linked");
  } catch (error) {
    failed(error);
  } finally {
    saving.value = false;
  }
}
</script>
