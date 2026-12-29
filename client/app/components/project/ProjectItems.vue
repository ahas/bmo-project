<template>
  <!-- The things the project links (`docs/design.md`, 「The console surface」, 「A link grants nothing」): its sections
       in their order with their items, each shown as its source answers it for the reader — its title opening it at
       the path its source gave — or as an entry the reader cannot open, or as gone; and the picker that adds one.
       A kind that stands in a tab of its own is left to that tab. -->
  <div class="flex flex-col pb-(--bmo-create-room)">
    <div v-if="editable" class="flex flex-wrap items-center gap-2 border-b border-default px-4 py-2">
      <UButton icon="i-material-symbols-add-link" :label="$t('project.action.link')" @click="picking = true" />
      <UButton v-if="!naming" color="neutral" variant="ghost" icon="i-material-symbols-create-new-folder-outline" :label="$t('project.action.add_section')" @click="naming = true" />
      <form v-else class="flex min-w-0 flex-1 gap-2" @submit.prevent="addSection">
        <UInput v-model="newSection" class="min-w-0 flex-1" autofocus :placeholder="$t('project.placeholder.section')" :aria-label="$t('project.placeholder.section')" @keydown.escape="naming = false" />
        <UButton type="submit" color="neutral" variant="outline" :label="$t('project.action.add')" :disabled="newSection.trim().length === 0" />
      </form>
    </div>

    <EmptyState v-if="read && shown.length === 0" class="px-4 py-10" :text="$t('project.message.no_items')" />

    <section v-for="group in groups" :key="group.id ?? 'none'" :aria-label="group.name">
      <div class="flex min-h-10 items-center gap-2 px-4 pt-3">
        <h2 class="text-sm font-medium text-muted">{{ group.name }}</h2>
        <IconButton v-if="editable && group.id" class="ms-auto" :label="$t('project.action.remove_section')" icon="i-material-symbols-delete-outline" @click="removeSection(group.id)" />
      </div>
      <ul class="flex flex-col">
        <li v-for="item in group.items" :key="item.id" class="flex min-h-14 items-center gap-3 border-b border-default px-4 py-2">
          <UIcon :name="iconOf(item)" class="size-5 shrink-0 text-muted" />
          <span class="flex min-w-0 flex-1 flex-col">
            <ULink v-if="item.resolved?.state === 'ok' && item.resolved.path" raw :to="item.resolved.path" :data-opens-side="props.beside ? '' : undefined" class="truncate text-sm text-highlighted underline-offset-2 hover:text-primary hover:underline active:text-primary">{{ item.resolved.title }}</ULink>
            <span v-else class="truncate text-sm text-muted">{{ labelOf(item) }}</span>
            <span class="truncate text-sm text-muted">{{ kindLabel(props.sources ?? [], locale, item.source, item.kind) }}<template v-if="item.why"> · {{ item.why }}</template></span>
          </span>
          <IconButton v-if="item.resolved?.sharePath" :label="$t('project.action.share')" icon="i-material-symbols-share-outline" :to="item.resolved.sharePath" :data-opens-side="props.beside ? item.resolved.title : undefined" />
          <IconButton v-if="editable" :label="$t('project.action.unlink')" icon="i-material-symbols-link-off" @click="unlink(item)" />
        </li>
      </ul>
    </section>

    <LinkDialog v-model:open="picking" :project="props.project" :sections="sections" @linked="load" />
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { PROSE } from "../../domain/prose";
import { kindIcon, kindLabel, kindOf } from "../../domain/kinds";
import LinkDialog from "./LinkDialog.vue";

import type { Item, Project, Section, Source } from "../../../shared/types";

// `sources` is none until it is first read: which items have a tab of their own is not known before.
// `beside` is whether the tab stands in the console's side panel, where the things listed here open.
const props = defineProps<{ project: Project; sources: Source[] | null; beside?: boolean }>();

const { t, locale } = useI18n();
const { api, failed, attempt } = useProject();

const items = ref<Item[]>([]);
const sections = ref<Section[]>([]);
const opened = ref(false);
const read = computed(() => opened.value && props.sources !== null);
const shown = computed(() => (read.value ? items.value.filter((item) => !kindOf(props.sources ?? [], item.source, item.kind)?.tab) : []));
const picking = ref(false);
const newSection = ref("");
const naming = ref(false);

const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));
const groups = computed(() => {
  const standing = sections.value.map((section) => ({ id: section.id as string | null, name: section.name, items: shown.value.filter((item) => item.section === section.id) }));
  const loose = shown.value.filter((item) => item.section === null);
  return [...standing, ...(loose.length ? [{ id: null, name: t("project.label.no_section"), items: loose }] : [])];
});

function iconOf(item: Item): string {
  if (item.resolved?.icon) return item.resolved.icon;
  switch (item.resolved?.state) {
    case "gone":
      return "i-material-symbols-link-off";
    case "refused":
      return "i-material-symbols-lock-outline";
    case "unreachable":
      return "i-material-symbols-cloud-off-outline";
    default:
      return kindIcon(props.sources ?? [], item.source, item.kind);
  }
}

function labelOf(item: Item): string {
  return t(`project.item.${item.resolved?.state ?? "unreachable"}`);
}

async function load(): Promise<void> {
  try {
    const answer = await api.open(props.project.id);
    items.value = answer.items;
    sections.value = answer.sections;
    opened.value = true;
  } catch (error) {
    failed(error);
  }
}

async function addSection(): Promise<void> {
  if (await attempt(() => api.addSection(props.project.id, newSection.value.trim()))) {
    newSection.value = "";
    naming.value = false;
    await load();
  }
}

async function removeSection(section: string): Promise<void> {
  const name = sections.value.find((standing) => standing.id === section)?.name;
  if (!(await askQuestion({ title: t("project.question.remove_section"), item: name, effect: t("project.question.remove_section_effect"), confirm: t("project.action.remove_section") }))) return;
  if (await attempt(() => api.removeSection(props.project.id, section))) await load();
}

async function unlink(item: Item): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.unlink"), item: item.resolved?.title ?? item.ref, confirm: t("project.action.unlink") }))) return;
  if (await attempt(() => api.unlink(props.project.id, item.id))) await load();
}

onMounted(load);
</script>
