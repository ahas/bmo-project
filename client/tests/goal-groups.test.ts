import { describe, expect, test } from "bun:test";

import { goalGroups, itemsLeft } from "../app/domain/goal-groups";

import type { Goal, GoalState } from "../shared/types";

// The headings the project hands the console's job queue panel.

const goal = (id: string, state: GoalState, done = 0, total = 0): Goal => ({
  id,
  title: id,
  why: "",
  dueAt: null,
  state,
  position: 0,
  setBy: "1",
  setAt: 0,
  repositories: [],
  todos: [],
  progress: { done, total }
});

const t = (key: string): string => key;
const acts = { raise: () => {}, edit: () => {}, setState: () => {}, remove: () => {} };

describe("the goal headings", () => {
  test("stand under way first, then planned, then the done ones folded", () => {
    const groups = goalGroups([goal("d", "done"), goal("p", "planned"), goal("a", "active")], { t, now: 0, acts: null });

    expect(groups.map((group) => [group.value, group.folded])).toEqual([["a", false], ["p", false], ["d", true]]);
  });

  test("hand over each goal's progress for the console to draw", () => {
    expect(goalGroups([goal("a", "active", 1, 4)], { t, now: 0, acts: null })[0]?.progress).toEqual({ done: 1, all: 4 });
  });

  test("carry no menu where the reader may not edit", () => {
    expect(goalGroups([goal("a", "active")], { t, now: 0, acts: null })[0]?.menu).toBeUndefined();
  });

  test("set the state each menu entry names", () => {
    const set: GoalState[] = [];
    const [group] = goalGroups([goal("a", "active")], { t, now: 0, acts: { ...acts, setState: (_, state) => set.push(state) } });
    for (const act of group?.menu ?? []) if (act.label === "project.action.set_state") act.onSelect();

    expect(set).toEqual(["planned", "done"]);
  });

  test("tell how many items are left before a goal is set done", () => {
    expect(itemsLeft(goal("a", "active", 1, 4))).toBe(3);
  });
});
