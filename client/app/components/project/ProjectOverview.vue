<template>
  <!-- What the project is and where it is going (`docs/design.md`, 「The context」, 「Goals」): its description, its
       context written from the version that stands, its project goal with the conditions that show it reached, and
       its short-term goals with the TODO items serving each. -->
  <div class="flex flex-col gap-6 p-4">
    <p v-if="props.project.description" class="whitespace-pre-line text-sm text-default" :class="PROSE">{{ props.project.description }}</p>

    <section class="flex flex-col gap-2" aria-labelledby="project-context">
      <div class="flex min-h-9 items-center gap-2">
        <h2 id="project-context" class="font-medium text-highlighted">{{ $t("project.heading.context") }}</h2>
        <UButton v-if="editable && !writingContext" class="ms-auto" size="sm" color="neutral" variant="ghost" icon="i-material-symbols-edit-outline" :label="$t('project.action.edit')" @click="startContext" />
      </div>
      <template v-if="writingContext">
        <GrowingTextarea v-model="contextText" class="w-full" :rows="5" :aria-label="$t('project.heading.context')" />
        <div class="flex justify-end gap-2">
          <UButton color="neutral" variant="ghost" :label="$t('common.action.cancel')" @click="writingContext = false" />
          <UButton :label="$t('common.action.save')" :loading="saving" @click="saveContext" />
        </div>
      </template>
      <p v-else-if="context?.text" class="whitespace-pre-line text-sm" :class="PROSE">{{ context.text }}</p>
      <p v-else class="text-sm text-muted" :class="PROSE">{{ $t("project.message.no_context") }}</p>
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-goal">
      <div class="flex min-h-9 items-center gap-2">
        <h2 id="project-goal" class="font-medium text-highlighted">{{ $t("project.heading.goal") }}</h2>
        <UBadge v-if="goal?.reachedAt" color="success" variant="subtle" size="sm">{{ $t("project.status.reached") }}</UBadge>
        <span class="ms-auto flex gap-1">
          <UButton v-if="owner && goal?.statement && !goal.reachedAt" size="sm" color="neutral" variant="ghost" icon="i-material-symbols-flag-outline" :label="$t('project.action.reach_goal')" @click="reachGoal" />
          <UButton v-if="editable && !writingGoal" size="sm" color="neutral" variant="ghost" icon="i-material-symbols-edit-outline" :label="$t('project.action.edit')" @click="startGoal" />
        </span>
      </div>
      <template v-if="writingGoal">
        <GrowingTextarea v-model="goalStatement" class="w-full" :rows="2" :aria-label="$t('project.heading.goal')" />
        <UFormField :label="$t('project.label.conditions')" :help="$t('project.hint.conditions')" :ui="FIELD_HELP">
          <GrowingTextarea v-model="goalConditions" class="w-full" :rows="3" />
        </UFormField>
        <div class="flex justify-end gap-2">
          <UButton color="neutral" variant="ghost" :label="$t('common.action.cancel')" @click="writingGoal = false" />
          <UButton :label="$t('common.action.save')" :loading="saving" @click="saveGoal" />
        </div>
      </template>
      <template v-else-if="goal?.statement">
        <p class="whitespace-pre-line text-sm" :class="PROSE">{{ goal.statement }}</p>
        <ul v-if="goal.conditions.length" class="list-disc ps-5 text-sm text-muted" :class="PROSE">
          <li v-for="condition in goal.conditions" :key="condition">{{ condition }}</li>
        </ul>
      </template>
      <p v-else class="text-sm text-muted" :class="PROSE">{{ $t("project.message.no_goal") }}</p>
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-short-goals">
      <div class="flex min-h-9 items-center gap-2">
        <h2 id="project-short-goals" class="font-medium text-highlighted">{{ $t("project.heading.short_goals") }}</h2>
      </div>
      <form v-if="editable" class="flex gap-2" @submit.prevent="addShortGoal">
        <UInput v-model="newShortGoal" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.short_goal')" :aria-label="$t('project.placeholder.short_goal')" />
        <UButton type="submit" icon="i-material-symbols-add" :label="$t('project.action.add')" :disabled="newShortGoal.trim().length === 0" />
      </form>
      <p v-if="shortGoals.length === 0" class="text-sm text-muted" :class="PROSE">{{ $t("project.message.no_short_goals") }}</p>
      <ul class="flex flex-col">
        <li v-for="short in shortGoals" :key="short.id" class="flex flex-col gap-1 border-b border-default py-2">
          <div class="flex min-h-9 items-center gap-2">
            <span class="min-w-0 flex-1 truncate text-highlighted">{{ short.title }}</span>
            <UButton v-if="editable" size="sm" color="neutral" variant="ghost" icon="i-material-symbols-check" :label="$t('project.action.reached')" @click="setShortState(short, 'reached')" />
            <IconButton v-if="editable" :label="$t('project.action.drop')" icon="i-material-symbols-close" @click="setShortState(short, 'dropped')" />
          </div>
          <p v-if="short.why" class="text-sm text-muted" :class="PROSE">{{ short.why }}</p>
          <ul v-if="short.todos.length" class="flex flex-col gap-1 ps-4 text-sm">
            <li v-for="todo in short.todos" :key="todo.itemId" class="flex items-center gap-2">
              <UBadge color="neutral" variant="outline" size="sm">{{ $te(`project.todo_state.${todo.state}`) ? $t(`project.todo_state.${todo.state}`) : todo.state }}</UBadge>
              <span class="truncate">{{ todo.title }}</span>
            </li>
          </ul>
        </li>
      </ul>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";

import { reaches, useProject } from "../../composables/useProject";
import { FIELD_HELP, PROSE } from "../../domain/prose";

import type { Context, Goal, Project, ShortGoal } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const context = ref<Context | null>(null);
const goal = ref<Goal | null>(null);
const shortGoals = ref<ShortGoal[]>([]);
const writingContext = ref(false);
const writingGoal = ref(false);
const contextText = ref("");
const goalStatement = ref("");
const goalConditions = ref("");
const newShortGoal = ref("");
const saving = ref(false);

const live = computed(() => props.project.archivedAt === null);
const editable = computed(() => live.value && reaches(props.project.access, "edit"));
const owner = computed(() => live.value && props.project.access === "owner");

async function load(): Promise<void> {
  try {
    const [c, g, s] = await Promise.all([api.context(props.project.id), api.goal(props.project.id), api.shortGoals(props.project.id)]);
    context.value = c;
    goal.value = g;
    shortGoals.value = s.items;
  } catch (error) {
    failed(error);
  }
}

function startContext(): void {
  contextText.value = context.value?.text ?? "";
  writingContext.value = true;
}

function startGoal(): void {
  goalStatement.value = goal.value?.statement ?? "";
  goalConditions.value = (goal.value?.conditions ?? []).join("\n");
  writingGoal.value = true;
}

async function saveContext(): Promise<void> {
  saving.value = true;
  const ok = await attempt(async () => {
    context.value = await api.writeContext(props.project.id, contextText.value, context.value?.version ?? 0);
  }, t("project.message.saved"));
  saving.value = false;
  if (ok) writingContext.value = false;
}

async function saveGoal(): Promise<void> {
  saving.value = true;
  const conditions = goalConditions.value.split("\n").map((line) => line.trim()).filter((line) => line.length > 0);
  const ok = await attempt(async () => {
    goal.value = await api.writeGoal(props.project.id, goalStatement.value, conditions, goal.value?.version ?? 0);
  }, t("project.message.saved"));
  saving.value = false;
  if (ok) writingGoal.value = false;
}

async function reachGoal(): Promise<void> {
  await attempt(async () => {
    goal.value = await api.reachGoal(props.project.id);
  });
}

async function addShortGoal(): Promise<void> {
  const title = newShortGoal.value.trim();
  if (await attempt(() => api.setShortGoal(props.project.id, { title }))) {
    newShortGoal.value = "";
    await load();
  }
}

async function setShortState(short: ShortGoal, state: "reached" | "dropped"): Promise<void> {
  if (await attempt(() => api.changeShortGoal(props.project.id, short.id, { state }))) await load();
}

onMounted(load);
</script>
