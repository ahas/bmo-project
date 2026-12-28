import { describe, expect, test } from "bun:test";

import { sectionFor, settingsSections } from "../app/domain/settings-sections";

import type { Permission, Project } from "../shared/types";

// Which sections of a project's settings each reader is shown.

const project = (access: Permission, over: Partial<Project> = {}): Project => ({
  id: "p",
  name: "p",
  description: "",
  icon: "",
  pictureAt: null,
  color: "teal",
  owner: { kind: "person", account: "1" },
  access,
  room: null,
  queue: "project-p",
  offers: { pipelines: true },
  standing: { room: "ready", queue: "ready", members: "ready" },
  createdAt: 1,
  changedAt: 1,
  archivedAt: null,
  ...over
});

const panels = [{ service: "other", name: "kept", title: "other.title" }];
const keys = (held: Project): string[] => settingsSections(held, panels).map((section) => section.key);

const EVERYONE = ["members", "supervisors", "workers", "repositories"];

describe("the settings sections", () => {
  test("a reader and an editor see the people, the pipelines and other services' parts", () => {
    for (const access of ["read", "edit"] as const) expect(keys(project(access))).toEqual([...EVERYONE, "pipelines", "panel:other/kept"]);
  });

  test("a manager and the owner also see the name, the tags and keeping", () => {
    for (const access of ["manage", "owner"] as const) expect(keys(project(access))).toEqual([...EVERYONE, "identity", "tags", "pipelines", "panel:other/kept", "keeping"]);
  });

  test("an archived project keeps restoring and deleting, and nothing that writes its name or tags", () => {
    for (const access of ["manage", "owner"] as const) expect(keys(project(access, { archivedAt: 2 }))).toEqual([...EVERYONE, "pipelines", "panel:other/kept", "keeping"]);
    expect(keys(project("edit", { archivedAt: 2 }))).toEqual([...EVERYONE, "pipelines", "panel:other/kept"]);
  });

  test("a project without pipelines has no section for them", () => {
    expect(keys(project("read", { offers: { pipelines: false } }))).toEqual([...EVERYONE, "panel:other/kept"]);
  });

  test("an opening lands on the section or group it asks for, else the first", () => {
    const sections = settingsSections(project("manage"), panels);

    expect(sectionFor("tags", sections)?.key).toBe("tags");
    expect(sectionFor("project", sections)?.key).toBe("identity");
    expect(sectionFor("identity", settingsSections(project("read"), panels))?.key).toBe("members");
  });
});
