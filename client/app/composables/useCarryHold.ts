import { computed, nextTick, shallowRef } from "vue";

import type { ComputedRef } from "vue";

/** What a list draws from, and the hold put on it while one of its rows is carried. */
export interface CarryHold<T> {
  value: ComputedRef<T>;
  hold: (carried: boolean) => void;
}

/**
 * What a sortable list draws from, kept as it stood when a row was lifted until the row is down, so that no row comes,
 * goes or moves under a carry. The list answers a move right after it says the carry has ended, so the hold is let go
 * a tick later and the move is read off the rows it was made on.
 */
export function useCarryHold<T>(latest: () => T): CarryHold<T> {
  const held = shallowRef<{ value: T } | null>(null);
  const value = computed<T>(() => (held.value === null ? latest() : held.value.value));

  function hold(carried: boolean): void {
    if (carried) {
      held.value = { value: value.value };

      return;
    }

    const ended = held.value;

    // A row lifted again meanwhile holds the rows anew.
    void nextTick(() => {
      if (held.value === ended) held.value = null;
    });
  }

  return { value, hold };
}
