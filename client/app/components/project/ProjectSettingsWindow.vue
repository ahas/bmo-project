<template>
  <!-- A project's settings (`docs/design.md`, 「The console surface」): one large window over the screen, the list of
       sections at its left and the open one beside it. On a narrow screen it fills the screen and holds the list, and a
       section gone into stands over it as a sheet, so the back gesture returns to the list before it closes the window.
       A name or picture not saved is asked about before the window closes. -->
  <UModal
    :open="open"
    :title="$t('project.title_settings')"
    :fullscreen="narrow"
    :content="DIALOG"
    :ui="{ content: narrow ? '' : SIZE }"
    @update:open="(standing: boolean) => (standing ? (open = true) : void guard.leave())"
  >
    <template #content>
      <div v-if="narrow" class="flex h-full min-h-0 flex-col">
        <div class="flex h-14 shrink-0 items-center gap-2 px-4">
          <h2 class="min-w-0 flex-1 truncate ps-2.5 text-lg font-semibold text-highlighted">{{ $t("project.title_settings") }}</h2>
          <ShellClose @close="guard.leave()" />
        </div>

        <div ref="listBody" tabindex="-1" class="min-h-0 flex-1 overflow-y-auto px-4 pb-4 outline-none">
          <UNavigationMenu :items="listItems" orientation="vertical" />
        </div>

        <USlideover v-model:open="entered" side="right" :overlay="false" :transition="false" :title="title" :content="SHEET" :ui="{ content: 'max-w-none' }">
          <template #content>
            <div class="flex h-full min-h-0 flex-col">
              <div class="flex h-14 shrink-0 items-center gap-2 px-4">
                <IconButton :label="$t('project.action.back')" icon="i-material-symbols-arrow-back" @click="entered = false" />
                <h2 class="min-w-0 flex-1 truncate text-lg font-semibold text-highlighted">{{ title }}</h2>
                <ShellClose @close="guard.leave()" />
              </div>

              <div ref="sheetBody" tabindex="-1" class="min-h-0 flex-1 overflow-y-auto px-4 pb-4 outline-none">
                <ProjectSettingsSection v-if="section" :key="section.key" v-bind="sectionProps" :section="section.key" @changed="emit('changed')" @deleted="emit('deleted')" />
              </div>
            </div>
          </template>
        </USlideover>
      </div>

      <div v-else class="flex h-full min-h-0">
        <nav class="flex w-56 shrink-0 flex-col gap-2 overflow-y-auto border-e border-default p-4" :aria-label="$t('project.title_settings')">
          <h2 class="flex h-8 items-center px-2.5 text-lg font-semibold text-highlighted">{{ $t("project.title_settings") }}</h2>
          <UNavigationMenu :items="listItems" orientation="vertical" />
        </nav>

        <div class="flex min-w-0 flex-1 flex-col">
          <div class="flex h-16 shrink-0 items-center gap-2 px-4">
            <h2 class="min-w-0 flex-1 truncate text-lg font-semibold text-highlighted">{{ title }}</h2>
            <ShellClose @close="guard.leave()" />
          </div>

          <div ref="sectionBody" tabindex="-1" class="min-h-0 flex-1 overflow-y-auto px-4 pb-4 outline-none">
            <KeepAlive>
              <ProjectSettingsSection v-if="section" :key="section.key" v-bind="sectionProps" :section="section.key" @changed="emit('changed')" @deleted="emit('deleted')" />
            </KeepAlive>
          </div>
        </div>
      </div>
    </template>
  </UModal>
</template>

<script setup lang="ts">
import { computed, ref, useTemplateRef } from "vue";
import { useI18n } from "vue-i18n";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import ShellClose from "bmo-ui/app/components/ShellClose.vue";
import { useCloseGuard } from "bmo-ui/app/domain/form-save";
import { useNarrow } from "bmo-ui/app/domain/screen";

import { useIdentityDraft } from "../../composables/useIdentityDraft";
import { useOwnerPanels } from "../../composables/useOwnerPanels";
import { reaches } from "../../domain/access";
import { sectionFor, settingsSections } from "../../domain/settings-sections";
import ProjectSettingsSection from "./ProjectSettingsSection.vue";

import type { NavigationMenuItem } from "@nuxt/ui";
import type { Project } from "../../../shared/types";
import type { SettingsGroup } from "../../domain/settings-sections";

// One height whichever section is open, so moving between them does not move the window's edges.
const SIZE = "sm:max-w-4xl h-[min(44rem,calc(100dvh-4rem))]";
const GROUPS: SettingsGroup[] = ["people", "project"];

const props = defineProps<{
  project: Project;
  /** Bumped on each read of the project after a change, on which the sections read their lists again. */
  stamp: number;
  /** The section or the group of sections the window was opened on. */
  asked: string | null;
}>();

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ changed: []; deleted: [] }>();

const { t } = useI18n();
const narrow = useNarrow();
const panels = useOwnerPanels();
const draft = useIdentityDraft(() => props.project);
const guard = useCloseGuard(open, () => draft.dirty.value && props.project.archivedAt === null && reaches(props.project.access, "manage"), t);

const sections = computed(() => settingsSections(props.project, panels.value));
const chosen = ref(props.asked);
const section = computed(() => sectionFor(chosen.value, sections.value));
const title = computed(() => (section.value ? t(section.value.label) : ""));
// Gone into a section, on a narrow screen: at once where the window was opened on one.
const entered = ref(sections.value.some((one) => one.key === props.asked || one.group === props.asked));
const sectionProps = computed(() => ({ project: props.project, stamp: props.stamp, draft, panels: panels.value }));

// What the window and a section gone into hand the focus to as they open: the region that scrolls, rather than the
// first control in it.
const listBody = useTemplateRef<HTMLElement>("listBody");
const sheetBody = useTemplateRef<HTMLElement>("sheetBody");
const sectionBody = useTemplateRef<HTMLElement>("sectionBody");

function focusing(region: () => HTMLElement | null): { onOpenAutoFocus: (event: Event) => void } {
  return {
    onOpenAutoFocus: (event) => {
      event.preventDefault();
      region()?.focus({ preventScroll: true });
    }
  };
}

const DIALOG = focusing(() => (narrow.value ? listBody.value : sectionBody.value));
const SHEET = focusing(() => sheetBody.value);

const listItems = computed<NavigationMenuItem[][]>(() =>
  GROUPS.map((group) =>
    sections.value
      .filter((one) => one.group === group)
      .map((one) => ({
        label: t(one.label),
        icon: one.icon,
        active: !narrow.value && one.key === section.value?.key,
        trailingIcon: narrow.value ? "i-material-symbols-chevron-right" : undefined,
        onSelect: () => {
          chosen.value = one.key;
          entered.value = true;
        }
      }))
  ).filter((group) => group.length > 0)
);
</script>
