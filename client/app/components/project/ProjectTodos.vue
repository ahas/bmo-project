<template>
  <!-- The project's queue under its goals (`docs/design.md`, 「Goals」, 「The console surface」): the console's job queue
       panel, handed the queue, the functions over the project's goals, which it heads the items by, and those over its
       tags. -->
  <div class="flex min-h-0 flex-1 flex-col">
    <component :is="props.panel.component" :queue="props.project.queue" :goals="goals" :tags="tags" :reveal="props.asked ?? null" :on-revealed="props.onAsked" />
    <TodoDialog v-model:open="raising" :project="props.project" :goal="raisedUnder" />
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Refusal } from "bmo-ui/app/domain/relay-failure";

import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import TodoDialog from "./TodoDialog.vue";

import type { GoalFields, TodoGoalApi, TodoPanelOffer, TodoTagApi } from "../../composables/useTodoPanel";
import type { Goal, Project } from "../../../shared/types";

const props = defineProps<{
  project: Project;
  panel: TodoPanelOffer;
  /** The goal an address asked to see, until it has been shown. */
  asked?: string | null | undefined;
  onAsked?: (() => void) | undefined;
}>();

const { t, te } = useI18n();
const { api } = useProject();

const raising = ref(false);
const raisedUnder = ref<Goal | undefined>(undefined);

// The panel shows a refused call's words as they come, so a code the pack words is said in the pack's.
async function worded<T>(call: () => Promise<T>): Promise<T> {
  try {
    return await call();
  } catch (error) {
    if (error instanceof Refusal && te(`project.code.${error.code}`)) throw new Refusal(error.status, error.code, t(`project.code.${error.code}`), error.data);
    throw error;
  }
}

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));

const set = ({ dueAt, ...fields }: GoalFields) => api.setGoal(props.project.id, dueAt === null ? fields : { ...fields, dueAt });

async function move(item: number, goal: string | null): Promise<void> {
  const [refused] = (await api.moveTodos(props.project.id, [String(item)], goal)).refused;
  if (refused) throw new Refusal(409, refused.code, refused.error);
}

const goals = computed<TodoGoalApi>(() => {
  const project = props.project.id;
  return {
    editable: editable.value,
    list: () => worded(async () => (await api.goals(project)).items),
    create: (fields) => worded(() => set(fields)),
    change: (id, fields) => worded(() => api.changeGoal(project, id, fields)),
    remove: (id) => worded(async () => void (await api.removeGoal(project, id))),
    move: (item, goal) => worded(() => move(item, goal)),
    repositories: () => worded(async () => (await api.repositories(project)).items.map((included) => included.repository)),
    // The head's act names no goal, which leaves the form's own goal picker standing.
    raise: (goal) => {
      raisedUnder.value = goal ?? undefined;
      raising.value = true;
    }
  };
});

// A fresh object as the project is read again, which every change of its tags brings, has the panel reread them.
const tags = computed<TodoTagApi>(() => {
  const project = props.project.id;
  return {
    editable: editable.value,
    list: () => worded(async () => (await api.tags(project)).items),
    put: (item, ids) => worded(async () => void (await api.tagTodo(project, item, ids)))
  };
});
</script>
