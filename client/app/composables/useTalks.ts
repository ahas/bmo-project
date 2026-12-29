import { shallowRef } from "vue";

import type { ShallowRef } from "vue";
import type { ListPage, ProjectTalk } from "../../shared/types";

/** How long the projects heard of are gathered before they are read. */
const GATHER_MS = 300;

export interface Talks {
  /** The newest message of each project's room, by project. */
  talks: ShallowRef<ReadonlyMap<string, ProjectTalk>>;
  readAll: () => Promise<void>;
  /** A project's room was talked in. */
  heard: (project: string) => void;
  stop: () => void;
}

/**
 * The talks of the reader's projects. One read runs at a time, so an older answer never overtakes a newer one, and
 * what is asked meanwhile is read once after it. A failed read keeps what stood.
 */
export function useTalks(read: (project?: string) => Promise<ListPage<ProjectTalk>>, gatherMs = GATHER_MS): Talks {
  const talks = shallowRef<ReadonlyMap<string, ProjectTalk>>(new Map());
  const waiting = new Set<string>();
  let everyWanted = false;
  let queued: Promise<void> | null = null;
  let last = Promise.resolve();
  let gathering: ReturnType<typeof setTimeout> | null = null;

  function queue(): Promise<void> {
    queued ??= last = last.then(take);

    return queued;
  }

  async function take(): Promise<void> {
    const one = !everyWanted && waiting.size === 1 ? [...waiting][0] : undefined;
    const wanted = everyWanted || waiting.size > 0;

    queued = null;
    everyWanted = false;
    waiting.clear();
    if (!wanted) return;

    try {
      const { items } = await read(one);
      const next = new Map(one === undefined ? [] : talks.value);

      if (one !== undefined) next.delete(one);
      for (const talk of items) next.set(talk.project, talk);
      talks.value = next;
    } catch {
      // The line is no part to tell of as broken; the next event or read brings it.
    }
  }

  function readAll(): Promise<void> {
    everyWanted = true;

    return queue();
  }

  function heard(project: string): void {
    waiting.add(project);
    gathering ??= setTimeout(() => {
      gathering = null;
      void queue();
    }, gatherMs);
  }

  function stop(): void {
    if (gathering !== null) clearTimeout(gathering);
    gathering = null;
  }

  return { talks, readAll, heard, stop };
}
