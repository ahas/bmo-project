import { inject } from "vue";

import type { Component } from "vue";
import type { Goal, GoalState, Tag } from "../../shared/types";

// The console's job queue panel, which a screen lends a tab under the key bmo-ui's bundle contract names
// (`docs/console-bundles.md`, the job queue panel). Where no console offers it, the screen stands without the tab.

/** An act the screen adds to the panel: in its head, in a heading's menu or at the end of a row's menu. */
export interface LentAction {
  label: string;
  icon: string;
  onSelect: () => void;
}

export interface GoalFields {
  title: string;
  why: string;
  dueAt: number | null;
  repositories: string[];
}

/** The functions over the screen's goals the panel heads its items by. A refused call rejects with `code` and
 *  `message`, the words shown. */
export interface TodoGoalApi {
  editable: boolean;
  list: () => Promise<Goal[]>;
  create: (fields: GoalFields) => Promise<Goal>;
  change: (id: string, fields: Partial<GoalFields> & { state?: GoalState }) => Promise<Goal>;
  remove: (id: string) => Promise<void>;
  /** Null takes the item off every goal. */
  move: (item: number, goal: string | null) => Promise<void>;
  repositories: () => Promise<string[]>;
  /** Raises a new item, under a goal where one is named. */
  raise?: (goal: Goal | null) => void;
}

/** The functions over the screen's tags an item of its queue takes, refused as the goals' are. */
export interface TodoTagApi {
  editable: boolean;
  list: () => Promise<Tag[]>;
  /** The whole set of tags on the item. */
  put: (item: number, ids: string[]) => Promise<void>;
}

export interface TodoPanelOffer {
  component: Component;
}

export const CONSOLE_TODO_PANEL = "bmo-console-todo-panel";

/** The console's job queue panel, or null where the screen stands under no console that offers it. */
export function useTodoPanel(): TodoPanelOffer | null {
  return inject<TodoPanelOffer | null>(CONSOLE_TODO_PANEL, null);
}
