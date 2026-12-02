<script setup lang="ts">
// The dev host's own frame: the app root the layer asks its host for, a line saying what this is, and the
// bundle's pages rendering inside it. UApp is the overlay provider the question module opens through and the
// tooltip setting the layer holds; MessageIsland is the one place news is said, as the console says it; the two page
// layers show a cut line whole and name a button the library draws with its name as markup, the calendar's paging
// buttons among them, as the console stands them.
import { ko } from "@nuxt/ui/locale";
import { provide } from "vue";

import CutLineTip from "bmo-ui/app/components/CutLineTip.vue";
import MarkupButtonTip from "bmo-ui/app/components/MarkupButtonTip.vue";
import MessageIsland from "bmo-ui/app/components/MessageIsland.vue";
import { TOOLTIP_PROVIDER } from "bmo-ui/app/domain/tooltip";

import type { Person } from "../../app/composables/usePeople";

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
  person: async (user: string): Promise<Person | null> => COMPANY.find((one) => one.user === user) ?? null,
  me: async (): Promise<Person | null> => COMPANY[0] ?? null
});
</script>

<template>
  <UApp :locale="ko" :tooltip="TOOLTIP_PROVIDER" :toaster="null">
    <div class="flex h-dvh min-h-0 flex-col">
      <div class="flex h-10 shrink-0 items-center gap-2 border-b border-default bg-elevated px-3 text-sm text-muted">
        <NuxtLink to="/project" class="font-medium text-highlighted">bmo-project dev host</NuxtLink>
        <span>the bundle under a host of its own; the console relays at <code>/proxy/</code></span>
      </div>

      <div class="flex min-h-0 flex-1">
        <NuxtPage />
      </div>
    </div>

    <CutLineTip />
    <MarkupButtonTip />
    <MessageIsland />
  </UApp>
</template>
