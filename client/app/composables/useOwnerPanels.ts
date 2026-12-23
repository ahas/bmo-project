import { computed, inject } from "vue";

import type { Component, ComputedRef } from "vue";

// The pieces other services' bundles offer for the settings of a thing that holds others (bmo-ui's
// `docs/console-bundles.md`, panels). Where no console offers them, or no service does, there are none.

export interface OwnerPanel {
  service: string;
  name: string;
  /** The key of the panel's heading in its bundle's words. */
  title: string;
  component: Component;
}

interface PanelOffer {
  at: (place: string) => ComputedRef<OwnerPanel[]>;
}

export function useOwnerPanels(): ComputedRef<OwnerPanel[]> {
  return inject<PanelOffer | null>("bmo-console-panels", null)?.at("owner-settings") ?? computed(() => []);
}
