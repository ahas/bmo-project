import { inject } from "vue";

import type { Component } from "vue";

// The console's side panel, which a screen lends tabs of its own under the key bmo-ui's bundle contract names
// (`docs/console-bundles.md`, the side panel). Where no console offers it, the screen draws its own panel.

/** One tab lent to the panel: `wide` stands at the console's half-window width, `shares` is where a share page a link
 *  opened is read. */
export interface LentSideTab {
  value: string;
  label: string;
  icon: string;
  count?: number;
  wide?: boolean;
  shares?: boolean;
  component: Component;
  props?: Record<string, unknown>;
}

/** What the console offers of its side panel. */
export interface SidePanelOffer {
  lend: (tabs: () => LentSideTab[]) => () => void;
  choose: (value: string) => void;
  openQuestions?: () => void;
}

export const CONSOLE_SIDE_PANEL = "bmo-console-side-panel";

/** The console's side panel, or null where the screen stands under no console that offers one. */
export function useSidePanel(): SidePanelOffer | null {
  return inject<SidePanelOffer | null>(CONSOLE_SIDE_PANEL, null);
}
