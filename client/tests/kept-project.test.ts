import { describe, expect, test } from "bun:test";

import { forgetProject, keepProject, keptProject } from "../app/domain/kept-project";

import type { Project } from "../shared/types";

const project = (id: string): Project => ({ id }) as Project;

describe("the project kept for a returning screen", () => {
  test("is read back under the same holder and id alone", () => {
    const holder = {};
    keepProject(holder, project("a"));

    expect(keptProject(holder, "a")?.id).toBe("a");
    expect(keptProject({}, "a")).toBeNull();
    expect(keptProject(holder, "b")).toBeNull();
  });

  test("is not kept where the console hands no holder", () => {
    keepProject(null, project("a"));

    expect(keptProject(null, "a")).toBeNull();
  });

  test("is forgotten by its own id only", () => {
    const holder = {};
    keepProject(holder, project("a"));

    forgetProject(holder, "b");
    expect(keptProject(holder, "a")?.id).toBe("a");
    forgetProject(holder, "a");
    expect(keptProject(holder, "a")).toBeNull();
  });
});
