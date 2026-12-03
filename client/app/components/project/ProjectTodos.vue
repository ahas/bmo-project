<template>
  <!-- The project's TODO queue in bmo-job (`docs/design.md`, 「What a project carries」): every item of it in the
       queue's own order whatever goal it names, with its state and what is done to it here, and a new one raised,
       open to be worked at once on the reader's worker of its role or the model named. The work grouped by goal
       stands in the goals view; this is the queue itself. -->
  <div class="flex flex-col pb-(--bmo-create-room)">
    <!-- At a desk's width the add stands at the right end of this view's own row; on a phone the shared control
         floats it and leaves nothing in the row, so no empty row is drawn for it. -->
    <div v-if="editable && !narrow" class="flex min-h-9 shrink-0 items-center justify-end border-b border-default px-4">
      <CreateButton :label="$t('project.action.new_todo')" @click="raising = true" />
    </div>

    <p v-if="read && todos.length === 0" class="px-4 py-10 text-center text-sm text-muted" :class="PROSE">{{ $t("project.message.no_todos") }}</p>

    <ul class="flex flex-col">
      <TodoRow
        v-for="todo in todos"
        :key="todo.id"
        :project="project.id"
        :todo="todo"
        :goals="goals"
        :editable="editable"
        @changed="load"
      />
    </ul>

    <TodoDialog v-model:open="raising" :project="project" @raised="load" />

    <CreateButton v-if="editable && narrow" :label="$t('project.action.new_todo')" @click="raising = true" />
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import CreateButton from "bmo-ui/app/components/CreateButton.vue";
import { useNarrow } from "bmo-ui/app/domain/screen";

import { reaches, useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";
import TodoDialog from "./TodoDialog.vue";
import TodoRow from "./TodoRow.vue";

import type { Goal, Project, Todo } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

const { api, failed } = useProject();
const narrow = useNarrow();

const todos = ref<Todo[]>([]);
const goals = ref<Goal[] | null>(null);
const read = ref(false);
const raising = ref(false);

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));

async function load(): Promise<void> {
  try {
    const [queue, held] = await Promise.all([api.todos(props.project.id), api.goals(props.project.id)]);
    todos.value = queue.items;
    goals.value = held.items;
    read.value = true;
  } catch (error) {
    failed(error);
  }
}

onMounted(load);
</script>
