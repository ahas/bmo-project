import { computed, ref, shallowRef } from "vue";

import { changedMarks } from "../domain/list";

import type { ComputedRef, Ref } from "vue";
import type { MarkChange } from "../domain/list";
import type { ProjectMark } from "../../shared/types";

/** A change a reader asks of one project's marks; a flag left out stands as it is when the change is made. */
export type MarkAsk = Pick<MarkChange, "project"> & Partial<Omit<MarkChange, "project">>;

export interface Marks {
  /** The marks as the service last answered them. */
  confirmed: Ref<ProjectMark[]>;
  /** The confirmed marks with every change still on its way. */
  shown: ComputedRef<ProjectMark[]>;
  put: (ask: MarkAsk) => Promise<void>;
}

export interface MarkCalls {
  save: (change: MarkChange) => Promise<ProjectMark>;
  failed: (error: unknown) => void;
  /** Reads the list again once a change has been answered, kept or refused. */
  settled: () => unknown;
}

/**
 * The reader's marks, each change shown the moment it is asked and written one at a time in the order asked, so a later
 * write never overtakes an earlier one. A change the service refuses is taken back alone.
 */
export function useMarks({ save, failed, settled }: MarkCalls): Marks {
  const confirmed = ref<ProjectMark[]>([]);
  const waiting = shallowRef<MarkAsk[]>([]);
  const shown = computed(() => waiting.value.reduce<ProjectMark[]>((marks, ask) => changedMarks(marks, filled(marks, ask)), confirmed.value));
  let written = Promise.resolve();

  function put(ask: MarkAsk): Promise<void> {
    waiting.value = [...waiting.value, ask];
    written = written.then(() => write(ask));

    return written;
  }

  async function write(ask: MarkAsk): Promise<void> {
    try {
      confirmed.value = changedMarks(confirmed.value, await save(filled(confirmed.value, ask)));
    } catch (error) {
      failed(error);
    }

    waiting.value = waiting.value.slice(1);
    void settled();
  }

  return { confirmed, shown, put };
}

// The service writes both flags at once, so the one not asked about is sent as it stands.
function filled(marks: readonly ProjectMark[], ask: MarkAsk): MarkChange {
  const held = marks.find((mark) => mark.project === ask.project);

  return { ...ask, pinned: ask.pinned ?? held?.pinned ?? false, hidden: ask.hidden ?? held?.hidden ?? false };
}
