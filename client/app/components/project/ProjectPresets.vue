<template>
  <!-- The project's own research presets beside the shared ones (`docs/api.md`, 「Pipelines and presets」), edited in the
       console's lent list. -->
  <OwnedSection
    id="project-presets"
    :heading="$t('project.heading.presets')"
    :default-label="$t('project.label.default_preset')"
    :empty="$t('project.message.no_presets')"
    :list="rows"
    :failed="unread"
    :editable="props.editable"
    :lent="offer !== null"
    @choose="choose"
    @remove="remove"
    @open="show"
  />
  <EditorWindow v-if="offer !== null" v-model:open="editing" :title="$t('project.heading.presets')">
    <div class="p-4"><component :is="offer.component" :api="calls" :editable="props.editable" /></div>
  </EditorWindow>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useLentEditors } from "../../composables/useLentEditors";
import { useOwned } from "../../composables/useOwned";
import { useProject } from "../../composables/useProject";
import EditorWindow from "./EditorWindow.vue";
import OwnedSection from "./OwnedSection.vue";

const props = defineProps<{ project: string; editable: boolean; stamp: number }>();

const { t } = useI18n();
const { api, attempt } = useProject();
const offer = useLentEditors().presets;
const id = props.project;
const { list, unread, reread } = useOwned(() => api.presets(id), () => props.stamp);
const rows = computed(() => (list.value === null ? null : { default: list.value.default, own: list.value.presets.map((one) => ({ name: one.name, note: one.purpose })), shared: list.value.shared.map((one) => ({ name: one.name, note: one.purpose })) }));

const editing = ref(false);

// The calls the lent list makes, each on this project's own routes.
const calls = {
  list: () => api.presets(id),
  put: (name: string, preset: object) => api.putPreset(id, name, preset),
  remove: async (name: string) => void (await api.removePreset(id, name)),
  setDefault: async (name: string) => void (await api.choosePreset(id, name))
};

function show(): void {
  editing.value = true;
}

// The editor writes on its own, so the section reads again as its window closes.
watch(editing, (standing) => {
  if (!standing) void reread();
});

async function choose(name: string | null): Promise<void> {
  await attempt(() => api.choosePreset(id, name), t("project.message.saved"));
  await reread();
}

async function remove(name: string): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.remove_preset"), item: name, confirm: t("project.action.delete") }))) return;
  await attempt(() => api.removePreset(id, name));
  await reread();
}
</script>
