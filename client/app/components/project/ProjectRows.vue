<template>
  <!-- The pinned and unpinned projects as one sortable list (`docs/design.md`, 「The console surface」): each project
       behind its drag handle while the list is being arranged, the titles that part the groups and the lines saying a
       side holds none pushed aside and landed on but never picked up. The list stands still while a row is carried. -->
  <SortableList :items="stood.rows" :item-key="keyOf" :item-label="labelOf" :movable="movable" list-class="flex flex-col" :on-move="move" @carry="hold">
    <template #row="{ item: row, index }">
      <h2 v-if="row.kind === 'title'" class="px-4 pt-4 pb-1 text-sm font-medium text-muted">{{ labelOf(row) }}</h2>
      <div v-else-if="row.kind === 'none'" class="flex min-h-14 items-center border-b border-default">
        <ArrangeHandle :shown="handled" />
        <p class="flex min-w-0 flex-1 items-center gap-3 px-4 text-sm text-muted">
          <span class="w-8 shrink-0" aria-hidden="true" />
          <span class="truncate">{{ labelOf(row) }}</span>
        </p>
      </div>
      <ProjectRow
        v-else
        :project="row.project"
        :mark="markOf.get(row.project.id)"
        :query="props.query"
        :chosen="row.project.id === props.chosen"
        :unread="props.unreadOf(row.project)"
        :to="props.addressOf(row.project)"
        @act="(picked) => emit('act', row.project, picked)"
      >
        <template #handle>
          <ArrangeHandle :shown="handled" :index="index" />
        </template>
      </ProjectRow>
    </template>
  </SortableList>
  <p class="sr-only" role="status" aria-live="polite">{{ said }}</p>
</template>

<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import { useI18n } from "vue-i18n";
import SortableList from "bmo-ui/app/components/SortableList.vue";

import ArrangeHandle from "./ArrangeHandle.vue";
import ProjectRow from "./ProjectRow.vue";
import { useCarryHold } from "../../composables/useCarryHold";
import { carriedChange } from "../../domain/list";

import type { ListRow, MarkChange, MenuAct } from "../../domain/list";
import type { Project, ProjectMark } from "../../../shared/types";

const props = defineProps<{
  rows: ListRow[];
  carriable: boolean;
  /** Whether the reader is changing the order, which alone brings the handles out. */
  arranging: boolean;
  marks: ProjectMark[];
  query: string;
  /** The id of the project whose room stands beside the list. */
  chosen: string;
  unreadOf: (project: Project) => number;
  addressOf: (project: Project) => string;
}>();

const emit = defineEmits<{ act: [project: Project, picked: MenuAct]; moved: [change: MarkChange] }>();

const { t } = useI18n();

const markOf = computed(() => new Map(props.marks.map((mark) => [mark.project, mark])));
// What a carry reads its places off.
const { value: stood, hold } = useCarryHold(() => ({ rows: props.rows, carriable: props.carriable, marks: props.marks }));

const handled = computed(() => props.arranging && stood.value.carriable);

const keyOf = (row: ListRow): string => row.key;
const movable = (): boolean => stood.value.carriable;

function labelOf(row: ListRow): string {
  if (row.kind === "project") return row.project.name;
  if (row.kind === "title") return t(`project.group.${row.section}`);

  return t(row.key === "pinned-none" ? "project.message.pinned_none" : "project.message.unpinned_none");
}

const said = ref("");

function move(from: number, to: number): Promise<void> | undefined {
  const change = carriedChange(stood.value.rows, stood.value.marks, from, to);

  if (change === null) return undefined;

  const wasPinned = stood.value.marks.some((mark) => mark.project === change.project && mark.pinned);

  if (change.pinned !== wasPinned) {
    said.value = t(change.pinned ? "project.status.pinned" : "project.status.unpinned", { name: labelOf(stood.value.rows[from]!) });
  }

  emit("moved", change);

  return nextTick();
}
</script>
