<template>
  <!-- One project in the list: its face, its name, the line it is handed (and where a search hit the description alone), and, on a project the reader does not own,
       their role on it, and the reader's unread messages in its room; the one whose room stands beside the list is
       marked as the current one. A right press or a held finger opens its menu; the act picked is the screen's to make.
       A drag handle the list hands it stands before it, outside the menu's press and taking no room while absent. -->
  <div
    class="flex items-center border-b border-default transition-colors hover:has-[a:hover]:bg-elevated has-[a:active]:bg-accented"
    :class="props.chosen ? 'bg-elevated' : ''"
  >
    <slot name="handle" />
    <UContextMenu :items="menu" :modal="false" @update:open="onMenu">
      <div ref="surface" class="min-w-0 flex-1" @pointerdown.capture="notePointer" @click.capture="swallowLift">
        <RouterLink
          :to="props.to"
          :aria-current="props.chosen ? 'page' : undefined"
          :aria-description="props.unread ? $t('project.aria.unread', { count: countText(props.unread) }) : undefined"
          class="flex min-h-14 items-center gap-3 px-4 py-2 focus-inset"
        >
          <UAvatar v-bind="projectFace(props.project)" size="md" class="shrink-0" />
          <div class="flex min-w-0 flex-1 flex-col">
            <SearchText :text="props.project.name" :query="props.query" class="truncate text-sm text-highlighted" />
            <SearchText v-if="props.line" :text="props.line" :query="props.query" class="truncate text-sm text-muted" />
            <SearchHit :match="match" :query="props.query" />
          </div>
          <UBadge v-if="props.project.access !== 'owner'" color="neutral" variant="subtle" size="sm" class="shrink-0">{{ $t(`project.permission.${props.project.access}`) }}</UBadge>
          <UBadge v-if="props.unread" v-bind="COUNT_BADGE" color="primary" class="shrink-0" data-unread>{{ props.unread > 99 ? "99+" : props.unread }}</UBadge>
        </RouterLink>
      </div>
    </UContextMenu>
  </div>
</template>

<script setup lang="ts">
import { computed, useTemplateRef } from "vue";
import { useI18n } from "vue-i18n";
import { RouterLink } from "vue-router";
import SearchHit from "bmo-ui/app/components/SearchHit.vue";
import SearchText from "bmo-ui/app/components/SearchText.vue";
import { useHoldMenu } from "bmo-ui/app/domain/holdmenu";
import { COUNT_BADGE, countText } from "bmo-ui/app/domain/numbers";
import { matchFields } from "bmo-ui/shared/search";

import { menuActs, rowFields } from "../../domain/list";
import { projectFace } from "../../domain/pickers";

import type { ContextMenuItem } from "@nuxt/ui";
import type { MenuAct } from "../../domain/list";
import type { Project, ProjectMark } from "../../../shared/types";

const props = defineProps<{ project: Project; line: string; to: string; mark?: ProjectMark; query?: string; chosen?: boolean; unread?: number }>();

const emit = defineEmits<{ act: [act: MenuAct] }>();

const { t, locale } = useI18n();

const match = computed(() => matchFields(rowFields(props.project, props.line, t("project.label.description")), props.query, locale.value));

const ICONS: Record<MenuAct, string> = {
  pin: "i-material-symbols-keep-outline",
  unpin: "i-material-symbols-keep-off-outline",
  rename: "i-material-symbols-edit-outline",
  settings: "i-material-symbols-settings-outline",
  hide: "i-material-symbols-visibility-off-outline",
  unhide: "i-material-symbols-visibility-outline",
  archive: "i-material-symbols-inventory-2-outline",
  restore: "i-material-symbols-unarchive-outline",
  delete: "i-material-symbols-delete-outline"
};

const menu = computed<ContextMenuItem[][]>(() =>
  menuActs(props.project, props.mark).map((group) =>
    group.map((act) => ({
      label: t(`project.action.${act}`),
      icon: ICONS[act],
      color: act === "delete" ? ("error" as const) : undefined,
      onSelect: () => emit("act", act)
    }))
  )
);

// A held finger opens the menu through the layer's one long press; the finger's lift that follows is not also a press on
// the row, which would open the project.
const surface = useTemplateRef<HTMLElement>("surface");
useHoldMenu({ surface: () => surface.value });

const AFTER_MENU_MS = 1500;
let menuHeldAt = 0;
let pressedBy = "mouse";

function notePointer(event: PointerEvent): void {
  pressedBy = event.pointerType;
}

function onMenu(open: boolean): void {
  if (open && pressedBy === "touch") menuHeldAt = Date.now();
}

function swallowLift(event: MouseEvent): void {
  if (Date.now() - menuHeldAt < AFTER_MENU_MS) {
    event.preventDefault();
    event.stopPropagation();
    menuHeldAt = 0;
  }
}
</script>
