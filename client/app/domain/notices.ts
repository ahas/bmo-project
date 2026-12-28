// The project's notices in the shape the console's notices panel takes (bmo-ui's `docs/console-bundles.md`, the
// notices panel): item and question numbers as numbers, a question's choices and recommendation as words.

import type { Notices } from "../../shared/types";

export interface NoticeSource {
  name: string;
  queue: string;
  questions: {
    id: number;
    itemId: number;
    text: string;
    choices: string[];
    recommendation: string | null;
    state: "open" | "paused";
    dueAt: number | null;
  }[];
  checks: { id: number; title: string; check: string }[];
  done?: (ids: number[]) => Promise<number>;
  onItem?: (id: number) => void;
}

/** How many checks one call of the service marks done. */
const CHECKS_PER_CALL = 200;

function answerOf(recommendation: unknown): string | null {
  if (typeof recommendation !== "object" || recommendation === null || !("answer" in recommendation)) return null;
  return typeof recommendation.answer === "string" ? recommendation.answer : null;
}

export function noticeSource(given: {
  name: string;
  queue: string;
  notices: Notices | null;
  /** Marks the items' checks done and answers how many were; none where the reader may not. */
  done?: ((items: string[]) => Promise<number>) | undefined;
  onItem: (id: number) => void;
}): NoticeSource {
  const { name, queue, notices, done, onItem } = given;
  return {
    name,
    queue,
    questions: (notices?.questions ?? []).map((one) => ({
      id: Number(one.id),
      itemId: Number(one.itemId),
      text: one.text,
      choices: Array.isArray(one.choices) ? one.choices.filter((choice): choice is string => typeof choice === "string") : [],
      recommendation: answerOf(one.recommendation),
      state: one.state === "paused" ? "paused" : "open",
      dueAt: one.dueAt
    })),
    checks: (notices?.checks ?? []).map((one) => ({ id: Number(one.itemId), title: one.title, check: one.check })),
    onItem,
    ...(done === undefined
      ? {}
      : {
          done: async (ids: number[]) => {
            let cleared = 0;
            for (let at = 0; at < ids.length; at += CHECKS_PER_CALL) cleared += await done(ids.slice(at, at + CHECKS_PER_CALL).map(String));
            return cleared;
          }
        })
  };
}
