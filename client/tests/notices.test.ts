import { describe, expect, test } from "bun:test";

import { noticeSource } from "../app/domain/notices";

import type { Notices } from "../shared/types";

// What the console's notices panel is handed of a project's notices.

const notices: Notices = {
  questions: [{ id: "7", itemId: "12", title: "Pay", text: "Which card?", choices: ["Visa", "Any"], recommendation: { answer: "Any", why: "both work" }, state: "open", dueAt: 5 }],
  checks: [{ itemId: "13", title: "Sign in", check: "Try it" }]
};

const given = { name: "p1", queue: "project-p1", notices, onItem: () => {} };

describe("the project's notices", () => {
  test("are handed with numbers and words", () => {
    const source = noticeSource(given);

    expect(source.questions).toEqual([{ id: 7, itemId: 12, text: "Which card?", choices: ["Visa", "Any"], recommendation: "Any", state: "open", dueAt: 5 }]);
    expect(source.checks).toEqual([{ id: 13, title: "Sign in", check: "Try it" }]);
  });

  test("offer no way to mark a check done to a reader who may not", () => {
    expect("done" in noticeSource(given)).toBe(false);
  });

  test("mark the named checks done in calls the service takes, counting what was", async () => {
    const calls: number[] = [];
    const source = noticeSource({ ...given, done: async (items) => calls.push(items.length) && items.length });

    expect(await source.done?.(Array.from({ length: 201 }, (_, at) => at + 1))).toBe(201);
    expect(calls).toEqual([200, 1]);
  });

  test("let a refused call through, so no check is taken as done", async () => {
    const source = noticeSource({ ...given, done: () => Promise.reject(new Error("refused")) });

    await expect(source.done?.([13])).rejects.toThrow("refused");
  });
});
