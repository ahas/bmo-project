<template>
  <!-- The checklist of the chosen goal, or of none (`docs/design.md`, 「The console surface」): plain lines that one
       who may edit writes, ticks, takes out and drags into order. Nothing here is a job of the queue. A search stands
       the drag down, since the lines it leaves are not the order. -->
  <form v-if="editable" class="flex gap-2 border-b border-default px-4 py-2" @submit.prevent="add">
    <UInput v-model="text" class="min-w-0 flex-1" :maxlength="500" :placeholder="$t('project.placeholder.todo')" :aria-label="$t('project.placeholder.todo')" />
    <UButton type="submit" icon="i-material-symbols-add" :label="$t('project.action.new_todo')" :loading="adding" :disabled="text.trim().length === 0" />
  </form>
  <SortableList :items="found" :item-key="keyOf" :item-label="textOf" :movable="movable" list-class="flex flex-col" :on-move="move">
    <template #row="{ item, index }">
      <div class="flex min-h-12 items-center gap-1 border-b border-default ps-2 pe-4" :data-check-id="item.id">
        <SortableHandle v-if="editable" :index="index" />
        <UCheckbox
          :model-value="ticking[item.id] ?? item.done"
          :disabled="!editable || item.id in ticking"
          class="min-w-0 flex-1 items-center px-2"
          :ui="{ wrapper: 'min-w-0 flex-1', label: 'block py-3 font-normal' }"
          @update:model-value="tick(item, $event === true)"
        >
          <template #label>
            <SearchText :class="[PROSE, (ticking[item.id] ?? item.done) ? 'text-muted line-through' : 'text-highlighted']" :text="item.text" :query="query" />
          </template>
        </UCheckbox>
        <IconButton v-if="editable" :label="$t('project.action.delete')" icon="i-material-symbols-delete-outline" :loading="removing === item.id" @click="remove(item)" />
      </div>
    </template>
  </SortableList>
  <p v-if="found.length === 0" class="border-b border-default px-4 py-6 text-center text-sm text-muted" :class="PROSE">
    {{ lines.length > 0 ? $t("project.message.no_matches") : goal === null ? $t("project.message.no_todos") : $t("project.message.no_goal_todos") }}
  </p>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import SearchText from "bmo-ui/app/components/SearchText.vue";
import SortableHandle from "bmo-ui/app/components/SortableHandle.vue";
import SortableList from "bmo-ui/app/components/SortableList.vue";

import { useProject } from "../../composables/useProject";
import { PROSE } from "../../domain/prose";

import type { ChecklistEntry } from "../../../shared/types";

const props = defineProps<{
  project: string;
  /** The goal a line written here stands under, or null for none. */
  goal: string | null;
  /** The lines of that goal in their order, and those of them the search leaves. */
  lines: ChecklistEntry[];
  found: ChecklistEntry[];
  query: string;
  editable: boolean;
}>();

const emit = defineEmits<{ kept: [entry: ChecklistEntry]; removed: [id: string] }>();

const { api, attempt } = useProject();

const text = ref("");
const adding = ref(false);
const removing = ref<string | null>(null);
// The mark each line being written is pressed to, shown until the service answers.
const ticking = ref<Record<string, boolean>>({});

const keyOf = (line: ChecklistEntry): string => line.id;
const textOf = (line: ChecklistEntry): string => line.text;
const draggable = computed(() => props.editable && props.query === "");
const movable = (): boolean => draggable.value;

async function add(): Promise<void> {
  const words = text.value.trim();
  if (words === "" || adding.value) return;
  adding.value = true;
  const under = props.goal === null ? {} : { goal: props.goal };
  if (await attempt(async () => emit("kept", await api.addCheck(props.project, { text: words, ...under })))) text.value = "";
  adding.value = false;
}

async function tick(line: ChecklistEntry, done: boolean): Promise<void> {
  ticking.value[line.id] = done;
  await attempt(async () => emit("kept", await api.changeCheck(props.project, line.id, { done })));
  delete ticking.value[line.id];
}

// The line takes a place between the two it is set down between; the other goals' lines keep theirs.
function move(from: number, to: number): Promise<boolean> {
  const rest = [...props.found];
  const [line] = rest.splice(from, 1);
  const before = rest[to - 1]?.position;
  const after = rest[to]?.position;
  const position = before === undefined ? after! - 1 : after === undefined ? before + 1 : (before + after) / 2;
  return attempt(async () => emit("kept", await api.changeCheck(props.project, line!.id, { position })));
}

async function remove(line: ChecklistEntry): Promise<void> {
  removing.value = line.id;
  if (await attempt(() => api.removeCheck(props.project, line.id))) emit("removed", line.id);
  removing.value = null;
}
</script>
