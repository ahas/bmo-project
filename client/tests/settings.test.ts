import { describe, expect, test } from "bun:test";

import { changeFor, changeOf, followedEffort, formOf } from "../app/domain/settings";

import type { SupervisorSettings } from "../shared/types";

const opus = { provider: "acme", model: "large" };

const read: SupervisorSettings = {
  instructions: "Be brief.",
  model: { supervisor: opus, value: opus },
  effort: { supervisor: "high", value: "low" },
  origins: { instructions: "own", model: "supervisor", effort: "own", skills: "own", mcp: "supervisor" },
  skills: [
    { name: "code-review", builtIn: true, supervisor: true, change: "removed" },
    { name: "meeting-notes", builtIn: false, supervisor: false, change: null }
  ],
  mcp: [{ name: "drive", builtIn: true, supervisor: true, change: null }],
  mayAdd: true
};

describe("a supervisor's settings saved", () => {
  test("a form left as read changes nothing", () => {
    expect(changeOf(read, formOf(read))).toEqual({});
  });

  test("only what was changed is named, and what was given back is null", () => {
    const form = formOf(read);
    form.instructions = "";
    form.effort = null;
    form.model = { provider: "acme", model: "small" };

    expect(changeOf(read, form)).toEqual({ instructions: null, effort: null, provider: "acme", model: "small" });
  });

  test("a kind changed is named whole, what was set before among it", () => {
    const form = formOf(read);
    form.skills[1] = changeFor(read.skills[1]!, true);
    form.mcp[0] = changeFor(read.mcp[0]!, false);

    expect(changeOf(read, form)).toEqual({
      skills: { added: [{ name: "meeting-notes", builtIn: false }], removed: [{ name: "code-review", builtIn: true }] },
      mcp: { added: [], removed: [{ name: "drive", builtIn: true }] }
    });
  });

  test("a kind put back whole to the supervisor's is null", () => {
    const form = formOf(read);
    form.skills[0] = changeFor(read.skills[0]!, true);

    expect(changeOf(read, form)).toEqual({ skills: null });
  });
});

test("a model that does not take the supervisor's effort follows its own default", () => {
  const models = { providers: [{ provider: "acme", unread: null, models: [{ id: "small", efforts: [null, "low"] }, { id: "large", efforts: [null, "high"] }] }] };

  expect(followedEffort(read, models, { provider: "acme", model: "small" })).toBeNull();
  expect(followedEffort(read, models, { provider: "acme", model: "large" })).toBe("high");
});
