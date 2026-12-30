<script setup lang="ts">
// The dev host's own frame: the app root the layer asks its host for, a line saying what this is, and the
// bundle's pages rendering inside it. UApp is the overlay provider the question module opens through and the
// tooltip setting the layer holds; MessageIsland is the one place news is said, as the console says it; the two page
// layers show a cut line whole and name a button the library draws with its name as markup, the calendar's paging
// buttons among them, as the console stands them.
import { en, ja, ko, zh_cn } from "@nuxt/ui/locale";
import { computed, defineComponent, h, provide, reactive, ref, shallowRef, watchEffect } from "vue";
import { useI18n } from "vue-i18n";

import CutLineTip from "bmo-ui/app/components/CutLineTip.vue";
import MarkupButtonTip from "bmo-ui/app/components/MarkupButtonTip.vue";
import MessageIsland from "bmo-ui/app/components/MessageIsland.vue";
import { TOOLTIP_PROVIDER } from "bmo-ui/app/domain/tooltip";

import type { Person } from "../../app/composables/usePeople";
import type { LentSideTab, SidePanelOffer } from "../../app/composables/useSidePanel";

// A stand-in of the console's people directory (bmo-ui's `docs/console-bundles.md`, the people directory), so
// the screens' person rows are drawn as a console draws them: the accounts the browser tests stand as the
// reader's company, answered by name and organisation.
const COMPANY: Person[] = [
  { user: "1", name: "Mel Owner", organization: "Development", jobTitle: "" },
  { user: "7", name: "Bo Builder", organization: "Development", jobTitle: "Engineer" }
];

const findBy = (words: string): Person[] => COMPANY.filter((one) => `${one.name} ${one.organization} ${one.jobTitle}`.toLowerCase().includes(words.toLowerCase().trim()));

provide("bmo-console-people", {
  search: async (words: string): Promise<Person[]> => (words.trim() === "" ? [] : findBy(words)),
  person: async (user: string): Promise<Person | null> => COMPANY.find((one) => one.user === user) ?? null
});

// A stand-in of the console's unread counts of rooms (bmo-ui's `docs/console-bundles.md`, how a bundle mounts): the
// room the browser tests' first project holds has messages unread, past the number a badge writes out.
const UNREAD: Record<string, number> = { "77": 120 };

provide("bmo-console-room-unread", {
  counts: (rooms: () => readonly (number | string)[]) => {
    const counts = reactive<Record<string, number>>({});
    watchEffect(() => {
      for (const room of rooms()) counts[String(room)] = UNREAD[String(room)] ?? 0;
    });
    return counts;
  }
});

// A stand-in of the console's supervisor pictures (bmo-web's `docs/web.md`, "Agent faces"): one of the browser
// tests' supervisors has a picture.
const FACES: Record<string, string> = {
  u1: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 8 8'%3E%3Ccircle cx='4' cy='4' r='4' fill='teal'/%3E%3C/svg%3E"
};

provide("bmo-console-agent-faces", {
  face: (name: string, label: string) => (FACES[name] === undefined ? null : { src: FACES[name], alt: label })
});

// A stand-in of the console's job queue panel (bmo-ui's `docs/console-bundles.md`, the job queue panel): the headings
// read off the screen's goal functions, with its act that raises a job, pressable where the reader may change goals.
type Goals = { editable: boolean; list: () => Promise<{ id: string; title: string }[]>; raise?: (goal: { id: string; title: string } | null) => void };

provide("bmo-console-todo-panel", {
  component: defineComponent({
    props: { queue: { type: String, required: true }, goals: { type: Object, required: true }, reveal: String, onRevealed: Function },
    setup: (props) => {
      const { t } = useI18n();
      const held = ref<{ id: string; title: string }[]>([]);
      const revealed = ref<string | null>(null);
      const api = () => props.goals as Goals;
      void api().list().then((read) => (held.value = read));
      watchEffect(() => {
        if (!props.reveal || !held.value.some((one) => one.id === props.reveal)) return;
        revealed.value = props.reveal;
        props.onRevealed?.();
      });
      const raise = (goal: { id: string; title: string } | null) =>
        api().editable ? h("button", { type: "button", class: "px-2 py-1 text-sm", onClick: () => api().raise?.(goal) }, t("project.action.new_job")) : null;
      return () =>
        h("div", { class: "flex flex-col gap-2 overflow-y-auto p-4", "data-console-todo-panel": props.queue }, [
          h("div", [raise(null)]),
          ...held.value.map((one) => h("div", { "data-group": one.id, "data-revealed": String(revealed.value === one.id) }, [h("p", one.title), raise(one)]))
        ]);
    }
  })
});

// A stand-in of the console's notices panel (bmo-ui's `docs/console-bundles.md`, the notices panel): what the source
// lists, with a key to mark a check done only where the source hands one.
type Source = { name: string; questions: { id: number; text: string }[]; checks: { id: number; check: string }[]; done?: (ids: number[]) => Promise<number> };

provide("bmo-console-notices", {
  unread: (source: () => Source) => computed(() => source().questions.length + source().checks.length),
  component: defineComponent({
    props: { source: { type: Object, required: true } },
    setup: (props) => () => {
      const source = props.source as Source;
      return h("div", { class: "flex flex-col gap-2 p-4", "data-console-notices": source.name }, [
        ...source.questions.map((one) => h("p", one.text)),
        ...source.checks.map((one) =>
          h("div", { "data-notice-check": one.id }, [
            h("p", one.check),
            source.done ? h("button", { type: "button", "data-check-done": one.id, onClick: () => source.done?.([one.id]) }, "done") : null
          ])
        )
      ]);
    }
  })
});

// A stand-in of the console's lent pipeline editor (bmo-web's `docs/web.md`, "Lent editors"): it says what it was
// opened on. Offered unless the address says `no-editors`.
if (!new URLSearchParams(window.location.search).has("no-editors")) {
  provide("bmo-console-pipeline-editor", {
    component: defineComponent({
      props: { api: { type: Object, required: true }, editable: Boolean, pipeline: { type: String, default: "" } },
      setup: (props) => () => h("p", { class: "p-4", "data-console-editor": "pipeline" }, props.pipeline)
    })
  });
}

// A stand-in of the panels another service's bundle offers (bmo-ui's `docs/console-bundles.md`, panels): one at
// `owner-settings`, saying what it was handed. Offered unless the address says `no-panels`.
if (!new URLSearchParams(window.location.search).has("no-panels")) {
  const panel = {
    service: "stand-in",
    name: "stand-in",
    title: "project.title",
    component: defineComponent({
      props: { owner: { type: String, required: true }, editable: Boolean, stamp: { type: String, required: true } },
      setup: (props) => () => h("p", { class: "py-2 text-sm", "data-owner-panel": props.owner, "data-editable": String(props.editable) }, props.owner)
    })
  };
  provide("bmo-console-panels", { at: (place: string) => computed(() => (place === "owner-settings" ? [panel] : [])) });
}

// A stand-in of the console's side panel (bmo-ui's `docs/console-bundles.md`, the side panel), offered only where
// the address asks for it with `console-panel`, so a browser test drives the tabs a screen lends as a console would
// draw them; without it the screen draws its own panel, as under a console that offers none. A phone's width stands
// it under the page, where a console's drawer would stand over it.
const consolePanel = new URLSearchParams(window.location.search).has("console-panel");
const lender = shallowRef<(() => LentSideTab[]) | null>(null);
const lenderActs = shallowRef<(() => { label: string; onSelect: () => void }[]) | null>(null);
const chosen = ref<string | null>(null);
const lent = computed(() => lender.value?.() ?? []);
const shown = computed(() => lent.value.find((one) => one.value === chosen.value) ?? lent.value[0] ?? null);

if (consolePanel) {
  provide<SidePanelOffer>("bmo-console-side-panel", {
    lend: (tabs, actions) => {
      lender.value = tabs;
      lenderActs.value = actions ?? null;
      return () => {
        if (lender.value === tabs) lender.value = lenderActs.value = null;
      };
    },
    choose: (value) => (chosen.value = value)
  });
}

const LIBRARY_LOCALES: Record<string, typeof ko> = { ko, en, ja, "zh-CN": zh_cn };
const { locale } = useI18n();
</script>

<template>
  <UApp :locale="LIBRARY_LOCALES[locale]" :tooltip="TOOLTIP_PROVIDER" :toaster="null">
    <div class="flex h-dvh min-h-0 flex-col">
      <div class="flex h-10 shrink-0 items-center gap-2 border-b border-default bg-elevated px-3 text-sm text-muted">
        <NuxtLink to="/project" class="font-medium text-highlighted">bmo-project dev host</NuxtLink>
        <NuxtLink to="/elsewhere" class="text-primary">another screen</NuxtLink>
        <span>the bundle under a host of its own; the console relays at <code>/proxy/</code></span>
      </div>

      <div class="flex min-h-0 flex-1 max-md:flex-col">
        <NuxtPage />
        <aside v-if="consolePanel && lent.length > 0" class="flex w-96 shrink-0 flex-col border-s border-default max-md:h-1/2 max-md:w-full" data-console-panel>
          <div role="tablist" class="flex shrink-0 overflow-x-auto border-b border-default">
            <button
              v-for="one in lent"
              :key="one.value"
              role="tab"
              type="button"
              class="shrink-0 px-2 py-2 text-sm"
              :aria-selected="one.value === shown?.value"
              @click="chosen = one.value"
            >
              {{ one.label }}<template v-if="one.count"> {{ one.count }}</template>
            </button>
            <button v-for="act in lenderActs?.() ?? []" :key="act.label" type="button" class="ms-auto shrink-0 px-2 py-2 text-sm" @click="act.onSelect">
              {{ act.label }}
            </button>
          </div>
          <KeepAlive>
            <component :is="shown.component" v-if="shown" :key="shown.value" v-bind="shown.props ?? {}" />
          </KeepAlive>
        </aside>
      </div>
    </div>

    <CutLineTip />
    <MarkupButtonTip />
    <MessageIsland />
  </UApp>
</template>
