import { describe, expect, test } from "bun:test";

import { blankForm, changedFields, formOfOwn, switchedTools } from "../app/domain/own-supervisor";

import type { OwnSupervisor, OwnSupervisorChoices } from "../shared/types";

const CHOICES: OwnSupervisorChoices = {
  providers: [],
  skills: [{ name: "code-review", builtIn: true }],
  mcp: [],
  capabilities: ["web.read", "documents.file", "deploy"],
  unlimited: ["web.read", "documents.file"]
};

const HELD: OwnSupervisor = {
  name: "room-1",
  label: "Keeper",
  icon: null,
  persona: "Keeps.",
  provider: "acme",
  model: "large",
  effort: "high",
  toolsAllowed: ["web.read"],
  skills: [{ name: "code-review", builtIn: true }],
  mcp: [],
  liveOn: false,
  mayAdd: false
};

describe("what a project's own supervisor form sends", () => {
  test("a tool limit starts from what no limit gives, never from all that may be named", () => {
    expect(switchedTools(null, CHOICES.unlimited, "web.read", false)).toEqual(["documents.file"]);
    expect(switchedTools(["documents.file"], CHOICES.unlimited, "web.read", true)).toBeNull();
  });

  test("a new one names only what was chosen", () => {
    const opened = blankForm(CHOICES);
    const form = { ...opened, label: "Keeper", model: { provider: "acme", model: "large" } };

    expect(changedFields(opened, form)).toEqual({ label: "Keeper", provider: "acme", model: "large", effort: null });
  });

  test("a change names what changed and nothing that would add to what it is handed", () => {
    const opened = formOfOwn(HELD);

    expect(changedFields(opened, { ...opened })).toEqual({});
    expect(changedFields(opened, { ...opened, effort: null })).toEqual({ effort: null });
    expect(changedFields(opened, { ...opened, model: { provider: "acme", model: "small" }, effort: null })).toEqual({ provider: "acme", model: "small", effort: null });
  });
});
