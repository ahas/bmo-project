import { inject } from "vue";

import type { Component } from "vue";

// The console's job queue panel, which a screen lends a tab under the key bmo-ui's bundle contract names
// (`docs/console-bundles.md`, the job queue panel). Where no console offers it, the screen stands without the tab.

/** An act the screen adds to the panel: in its head, in a heading's menu or at the end of a row's menu. */
export interface LentAction {
  label: string;
  icon: string;
  onSelect: () => void;
}

/** One heading of the screen's: the items whose `goal` label is `value` stand under it. */
export interface LentGroup {
  value: string;
  title: string;
  line?: string;
  detail?: string;
  folded?: boolean;
  progress?: { done: number; all: number };
  menu?: LentAction[];
}

/** An item as the panel tells the screen of it. */
export interface LentRow {
  id: number;
  group: string | null;
}

export interface TodoPanelOffer {
  component: Component;
}

export const CONSOLE_TODO_PANEL = "bmo-console-todo-panel";

/** The console's job queue panel, or null where the screen stands under no console that offers it. */
export function useTodoPanel(): TodoPanelOffer | null {
  return inject<TodoPanelOffer | null>(CONSOLE_TODO_PANEL, null);
}
