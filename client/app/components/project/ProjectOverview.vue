<template>
  <!-- What the project is (`docs/design.md`, 「The context」): its description and its context written from the
       version that stands. Its goals and their work stand in the TODO view; only the line that leads there, with how
       many goals stand in each state, is kept here. -->
  <div class="flex flex-col gap-6 p-4">
    <div class="flex justify-end">
      <UButton size="sm" color="neutral" variant="outline" icon="i-material-symbols-settings-outline" :label="$t('project.action.settings')" data-project-settings @click="emit('settings')" />
    </div>

    <MarkdownText v-if="props.project.description" class="text-sm text-default" :body="props.project.description" />

    <section v-if="editable || context?.text" class="flex flex-col gap-2" aria-labelledby="project-context">
      <div class="flex min-h-9 items-center gap-2">
        <h2 id="project-context" class="text-sm font-medium text-highlighted">{{ $t("project.heading.context") }}</h2>
        <UButton v-if="editable && !writingContext" class="ms-auto" size="sm" color="neutral" variant="ghost" icon="i-material-symbols-edit-outline" :label="$t('project.action.edit')" @click="startContext" />
      </div>
      <template v-if="writingContext">
        <GrowingTextarea v-model="contextText" class="w-full" :rows="5" :aria-label="$t('project.heading.context')" />
        <div class="flex justify-end gap-2">
          <UButton color="neutral" variant="ghost" :label="$t('common.action.cancel')" @click="writingContext = false" />
          <UButton :label="$t('common.action.save')" :loading="saving" @click="saveContext" />
        </div>
      </template>
      <MarkdownText v-else-if="context?.text" class="text-sm" :body="context.text" />
      <EmptyState v-else :text="$t('project.message.no_context')" />
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-goals">
      <div class="flex min-h-9 items-center gap-2">
        <h2 id="project-goals" class="text-sm font-medium text-highlighted">{{ $t("project.heading.goals") }}</h2>
        <UButton
          class="ms-auto min-w-0"
          size="sm"
          color="neutral"
          variant="ghost"
          trailing-icon="i-material-symbols-chevron-right"
          :label="line"
          @click="toGoals"
        />
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";
import { countText } from "bmo-ui/app/domain/numbers";

import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { PROSE } from "../../domain/prose";
import MarkdownText from "./MarkdownText.vue";

import type { Context, Goal, Project } from "../../../shared/types";

const props = defineProps<{ project: Project }>();
const emit = defineEmits<{ goals: []; settings: [] }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const context = ref<Context | null>(null);
const goals = ref<Goal[]>([]);
const writingContext = ref(false);
const contextText = ref("");
const saving = ref(false);

const live = computed(() => props.project.archivedAt === null);
const editable = computed(() => live.value && reaches(props.project.access, "edit"));

const line = computed(() => {
  const held = goals.value.length;
  if (held === 0) return t("project.message.no_goals");
  return t("project.status.goals_count", { n: countText(held), done: countText(goals.value.filter((one) => one.state === "done").length) });
});

async function load(): Promise<void> {
  try {
    const [c, g] = await Promise.all([api.context(props.project.id), api.goals(props.project.id)]);
    context.value = c;
    goals.value = g.items;
  } catch (error) {
    failed(error);
  }
}

// The goals are headings of the TODO tab of the panel the overview stands in.
function toGoals(): void {
  emit("goals");
}

function startContext(): void {
  contextText.value = context.value?.text ?? "";
  writingContext.value = true;
}

async function saveContext(): Promise<void> {
  saving.value = true;
  const ok = await attempt(async () => {
    context.value = await api.writeContext(props.project.id, contextText.value, context.value?.version ?? 0);
  }, t("project.message.saved"));
  saving.value = false;
  if (ok) writingContext.value = false;
}

onMounted(load);
</script>
