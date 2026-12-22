<template>
  <!-- The project's own pipelines beside the shared ones (`docs/api.md`, 「Pipelines and presets」), edited in the
       console's lent editor. -->
  <OwnedSection
    id="project-pipelines"
    :heading="$t('project.heading.pipelines')"
    :default-label="$t('project.label.default_pipeline')"
    :empty="$t('project.message.no_pipelines')"
    :list="rows"
    :failed="unread"
    :editable="props.editable"
    :lent="offer !== null"
    opens
    @choose="choose"
    @remove="remove"
    @open="show"
  />
  <EditorWindow v-if="offer !== null" v-model:open="editing" :title="$t('project.heading.pipelines')" :dirty="dirty">
    <component :is="offer.component" :api="calls" :editable="props.editable" :layout-prefix="`project:${id}/`" :pipeline="opened ?? undefined" @dirty="(now: boolean) => (dirty = now)" />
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
const offer = useLentEditors().pipelines;
const id = props.project;
const { list, unread, reread } = useOwned(() => api.pipelines(id), () => props.stamp);
const rows = computed(() => (list.value === null ? null : { default: list.value.default, own: list.value.pipelines, shared: list.value.shared }));

const editing = ref(false);
const dirty = ref(false);
// The one the editor opens on; none leaves the editor its own choice.
const opened = ref<string | null>(null);

// The calls the lent editor makes, each on this project's own routes.
const calls = {
  list: () => api.pipelines(id),
  read: (name: string, version: number | null) => api.pipeline(id, name, version),
  create: (body: object) => api.makePipeline(id, body),
  change: (name: string, definition: object) => api.changePipeline(id, name, definition),
  remove: async (name: string) => void (await api.removePipeline(id, name)),
  setDefault: async (name: string) => void (await api.choosePipeline(id, name)),
  choices: () => api.pipelineChoices(id)
};

function show(name: string | null): void {
  opened.value = name;
  dirty.value = false;
  editing.value = true;
}

// The editor writes on its own, so the section reads again as its window closes.
watch(editing, (standing) => {
  if (!standing) void reread();
});

async function choose(name: string | null): Promise<void> {
  await attempt(() => api.choosePipeline(id, name), t("project.message.saved"));
  await reread();
}

async function remove(name: string): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.remove_pipeline"), item: name, confirm: t("project.action.delete") }))) return;
  await attempt(() => api.removePipeline(id, name));
  await reread();
}
</script>
