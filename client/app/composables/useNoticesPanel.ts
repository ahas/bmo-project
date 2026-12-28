import { inject } from "vue";

import type { Component, ComputedRef } from "vue";
import type { NoticeSource } from "../domain/notices";

// The console's notices panel, which a screen lends a tab under the key bmo-ui's bundle contract names
// (`docs/console-bundles.md`, the notices panel). Where no console offers it, the screen stands without the tab.

export interface NoticesPanelOffer {
  component: Component;
  /** Called in a component's setup: how many of the source's notices the reader has not marked read. */
  unread: (source: () => NoticeSource) => ComputedRef<number>;
}

export const CONSOLE_NOTICES = "bmo-console-notices";

/** The console's notices panel, or null where the screen stands under no console that offers it. */
export function useNoticesPanel(): NoticesPanelOffer | null {
  return inject<NoticesPanelOffer | null>(CONSOLE_NOTICES, null);
}
