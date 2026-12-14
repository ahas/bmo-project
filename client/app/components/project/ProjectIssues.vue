<template>
  <!-- The project's issues (`docs/design.md`, 「Issues」): open ones first and the most severe first among them, each
       opened in place with its body, its thread and the keys that move its state; a new one raised from the top. -->
  <div class="flex flex-col pb-(--bmo-create-room)">
    <form v-if="editable" class="flex flex-wrap gap-2 border-b border-default px-4 py-2" @submit.prevent="raise">
      <UInput v-model="title" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.issue')" :aria-label="$t('project.placeholder.issue')" />
      <ChoiceSelect v-model="severity" :items="severityItems" :ui="PICKER_LIST" value-key="value" class="w-28" :aria-label="$t('project.label.severity')" />
      <UButton type="submit" icon="i-material-symbols-add" :label="$t('project.action.raise')" :disabled="title.trim().length === 0" />
    </form>

    <p v-if="read && issues.length === 0" class="px-4 py-10 text-center text-sm text-muted" :class="PROSE">{{ $t("project.message.no_issues") }}</p>

    <ul class="flex flex-col">
      <IssueRow v-for="issue in issues" :key="issue.id" :project="project" :issue="issue" :goals="null" :editable="editable" @changed="load" />
    </ul>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";

import { reaches, useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";
import { PICKER_LIST } from "../../domain/pickers";
import IssueRow from "./IssueRow.vue";

import type { Issue, Project, Severity } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const issues = ref<Issue[]>([]);
const read = ref(false);
const title = ref("");
const severity = ref<Severity>("normal");

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));
const severityItems = computed(() => (["low", "normal", "high", "critical"] as const).map((value) => ({ label: t(`project.severity.${value}`), value })));

async function load(): Promise<void> {
  try {
    issues.value = (await api.issues(props.project.id)).items;
    read.value = true;
  } catch (error) {
    failed(error);
  }
}

async function raise(): Promise<void> {
  if (await attempt(() => api.raiseIssue(props.project.id, { title: title.value.trim(), severity: severity.value }))) {
    title.value = "";
    await load();
  }
}

onMounted(load);
</script>
