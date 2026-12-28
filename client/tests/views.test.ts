import { describe, expect, test } from "bun:test";

import { askedArrival, askedView, kindTabs } from "../app/domain/views";

import type { Source } from "../shared/types";

// Which tabs the attached services ask for, and the words an address opens them by.

const source = (name: string, kind: string, tab: boolean): Source => ({ name, label: {}, icon: "", kinds: [{ kind, name: {}, icon: "", tab }] });

describe("the views of attached kinds", () => {
  test("a kind that asks for a tab gets one, and an address kept from before still opens it", () => {
    const tabs = kindTabs([source("note", "note", false), source("artifact", "artifact", true), source("widgets", "gadget", true)]);

    expect(tabs.map((tab) => tab.value)).toEqual(["artifact", "gadget"]);
    expect(askedView("artifacts", tabs)).toBe("artifact");
    expect(askedView("artifacts", [])).toBeNull();
    expect(askedView("goals", [])).toBe("todos");
  });

  test("a kind whose word is already taken is named with its source", () => {
    const tabs = kindTabs([source("a", "page", true), source("b", "page", true), source("c", "people", true)]);

    expect(tabs.map((tab) => tab.value)).toEqual(["a.page", "b.page", "c.people"]);
  });
});

describe("an address that names a place", () => {
  test("a goal or a TODO item opens the TODO tab, and only a single goal is asked to be shown", () => {
    expect(askedArrival({ goal: "g1", todo: "12" })).toEqual({ goal: "g1" });
    expect(askedArrival({ todo: "12" })).toEqual({ goal: null });
    expect(askedArrival({ goal: "none" })).toEqual({ goal: null });
    expect(askedArrival({ goal: "all" })).toEqual({ goal: null });
    expect(askedArrival({ tab: "notices" } as { goal?: unknown })).toBeNull();
  });
});
