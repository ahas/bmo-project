<template>
  <!-- The pinned projects and, below them, the rest (`docs/design.md`, 「The console surface」): two lists, so no row is
       carried between them. While the list is being arranged each pinned project stands behind its drag handle and the
       control that unpins it. The pinned list stays mounted while empty, taking no room, so its first row unfolds and
       its last folds. Both lists stand still while a row is carried. -->
  <SortableList :items="stood.pinned" :item-key="keyOfProject" :item-label="nameOf" filling="unfolds" list-class="flex flex-col" :on-move="move" @carry="hold">
    <template #row="{ item: project, index }">
      <ProjectRow
        :project="project"
        :line="props.lineOf(project)"
        :mark="markOf.get(project.id)"
        :query="props.query"
        :chosen="project.id === props.chosen"
        :unread="props.unreadOf(project)"
        :to="props.addressOf(project)"
        @act="(picked) => emit('act', project, picked)"
      >
        <template #handle>
          <ArrangeHandle :shown="props.arranging" :index="index">
            <IconButton
              size="xs"
              class="focus-inset"
              icon="i-material-symbols-keep"
              :label="t('project.action.unpin_named', { name: project.name })"
              :data-unpin="project.id"
              @click="unpin(project, $event)"
            />
          </ArrangeHandle>
        </template>
      </ProjectRow>
    </template>
  </SortableList>
  <MovingList filling="unfolds" class="flex flex-col">
    <li v-for="row in stood.rows" :key="row.key">
      <h2 v-if="row.kind === 'title'" class="px-4 pt-4 pb-1 text-sm font-medium text-muted">{{ t(`project.group.${row.section}`) }}</h2>
      <ProjectRow
        v-else
        :project="row.project"
        :line="props.lineOf(row.project)"
        :mark="markOf.get(row.project.id)"
        :query="props.query"
        :chosen="row.project.id === props.chosen"
        :unread="props.unreadOf(row.project)"
        :to="props.addressOf(row.project)"
        @act="(picked) => emit('act', row.project, picked)"
      />
    </li>
  </MovingList>
  <p class="sr-only" role="status" aria-live="polite">{{ said }}</p>
</template>

<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import { useI18n } from "vue-i18n";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import MovingList from "bmo-ui/app/components/MovingList.vue";
import SortableList from "bmo-ui/app/components/SortableList.vue";

import ArrangeHandle from "./ArrangeHandle.vue";
import ProjectRow from "./ProjectRow.vue";
import { useCarryHold } from "../../composables/useCarryHold";
import { carriedChange } from "../../domain/list";

import type { ListRow, MarkChange, MenuAct } from "../../domain/list";
import type { Project, ProjectMark } from "../../../shared/types";

const props = defineProps<{
  pinned: Project[];
  rows: ListRow[];
  /** Whether the reader is arranging the pinned, which alone brings the handles out. */
  arranging: boolean;
  marks: ProjectMark[];
  query: string;
  /** The id of the project whose room stands beside the list. */
  chosen: string;
  unreadOf: (project: Project) => number;
  lineOf: (project: Project) => string;
  addressOf: (project: Project) => string;
}>();

const emit = defineEmits<{ act: [project: Project, picked: MenuAct]; moved: [change: MarkChange] }>();

const { t } = useI18n();

const markOf = computed(() => new Map(props.marks.map((mark) => [mark.project, mark])));
// What a carry reads its places off.
const { value: stood, hold } = useCarryHold(() => ({ pinned: props.pinned, rows: props.rows, marks: props.marks }));

const keyOfProject = (project: Project): string => project.id;
const nameOf = (project: Project): string => project.name;

const said = ref("");

function move(from: number, to: number): Promise<void> | undefined {
  const change = carriedChange(stood.value.pinned, stood.value.marks, from, to);

  if (change === null) return undefined;

  emit("moved", change);

  return nextTick();
}

/** Unpins a project and hands the focus to the next pinned row's control, else the previous one's. */
async function unpin(project: Project, event: Event): Promise<void> {
  // The console's sidebar shares the document, so the control is looked for in this list's own landmark.
  const list = (event.target as Element).closest("nav");
  const at = stood.value.pinned.findIndex((one) => one.id === project.id);
  const neighbour = stood.value.pinned[at + 1] ?? stood.value.pinned[at - 1];
  const target = neighbour === undefined ? "[data-arrange]" : `[data-unpin="${CSS.escape(neighbour.id)}"]`;

  said.value = t("project.status.unpinned", { name: project.name });
  emit("moved", { project: project.id, pinned: false, hidden: false });
  await nextTick();
  list?.querySelector<HTMLElement>(target)?.focus();
}
</script>
