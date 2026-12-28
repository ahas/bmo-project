import { describe, expect, test } from "bun:test";

import { useMarks } from "../app/composables/useMarks";

import type { MarkChange } from "../app/domain/list";
import type { ProjectMark } from "../shared/types";

describe("the reader's marks on their way", () => {
  test("show at once, are written one at a time, and a refused one is taken back alone", async () => {
    const sent: { change: MarkChange; answer: (mark: ProjectMark) => void; refuse: () => void }[] = [];
    const refused: unknown[] = [];
    let settled = 0;
    const marks = useMarks({
      save: (change) => new Promise((answer, refuse) => sent.push({ change, answer, refuse: () => refuse(new Error("refused")) })),
      failed: (error) => refused.push(error),
      settled: () => (settled += 1)
    });

    const pinned = marks.put({ project: "a", pinned: true });
    const hidden = marks.put({ project: "a", hidden: true });

    expect(marks.shown.value).toEqual([{ project: "a", pinned: true, hidden: true, position: 1 }]);
    await Promise.resolve();
    expect(sent).toHaveLength(1);

    sent[0]!.refuse();
    await pinned;

    expect(marks.shown.value).toEqual([{ project: "a", pinned: false, hidden: true, position: null }]);
    expect(sent[1]!.change).toEqual({ project: "a", pinned: false, hidden: true });

    sent[1]!.answer({ project: "a", pinned: false, hidden: true, position: null });
    await hidden;

    expect(marks.confirmed.value).toEqual([{ project: "a", pinned: false, hidden: true, position: null }]);
    expect(marks.shown.value).toEqual(marks.confirmed.value);
    expect(refused).toHaveLength(1);
    expect(settled).toBe(2);
  });
});
