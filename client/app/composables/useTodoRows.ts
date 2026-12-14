import { inject } from "vue";

import type { Component } from "vue";

// The console's job queue rows, which a screen borrows under the key bmo-ui's bundle contract names
// (`docs/console-bundles.md`, the job queue rows). Where no console offers them, the screen stands without the list.

/** What the console offers: a component taking `items`, the numbers to list, and `query`, the phrase the rows mark. */
export interface TodoRowsOffer {
  component: Component;
}

export const CONSOLE_TODO_ROWS = "bmo-console-todo-rows";

/** The console's job queue rows, or null where the screen stands under no console that offers them. */
export function useTodoRows(): TodoRowsOffer | null {
  return inject<TodoRowsOffer | null>(CONSOLE_TODO_ROWS, null);
}
