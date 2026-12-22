import { describe, expect, test } from "bun:test";

import { Refusal, Unreachable, createProjectApi } from "../app/domain/api";
import { projectFace } from "../app/domain/pickers";
import { EN, KO, keysOf } from "./words";

import type { Call } from "../app/domain/api";
import type { Project } from "../shared/types";

// The screens' calls go to the paths the service writes, each segment encoded; a refusal is told from a call that
// never landed; and the two word packs hold the same keys.

describe("the project api", () => {
  test("a call goes to the service's own path with its segments encoded", async () => {
    const asked: { path: string; options: unknown }[] = [];
    const call = (async (path: string, options?: unknown) => {
      asked.push({ path, options });
      return {};
    }) as Call;
    const api = createProjectApi(call);

    await api.unlink("p/1", "i 2");
    await api.raiseTodo("p1", { title: "T", brief: "B", role: "coder" });

    expect(asked[0]).toEqual({ path: "/projects/p%2F1/items/i%202", options: { method: "DELETE" } });
    expect(asked[1]?.path).toBe("/projects/p1/todos");
  });

  test("tags are kept at the project's tag paths, and each kind of entry is handed the whole list of its own", async () => {
    const asked: { path: string; options: unknown }[] = [];
    const api = createProjectApi((async (path: string, options?: unknown) => {
      asked.push({ path, options });
      return {};
    }) as Call);
    const tag = { name: "Bug", description: "A fault", color: "red" } as const;

    await api.tags("p/1");
    await api.addTag("p/1", tag);
    await api.changeTag("p/1", "g 2", tag);
    await api.removeTag("p/1", "g 2");
    await api.changeIssue("p/1", "x 3", { tags: ["g 2"] });

    expect(asked).toEqual([
      { path: "/projects/p%2F1/tags", options: undefined },
      { path: "/projects/p%2F1/tags", options: { method: "POST", body: tag } },
      { path: "/projects/p%2F1/tags/g%202", options: { method: "PATCH", body: tag } },
      { path: "/projects/p%2F1/tags/g%202", options: { method: "DELETE" } },
      { path: "/projects/p%2F1/issues/x%203", options: { method: "PATCH", body: { tags: ["g 2"] } } }
    ]);
  });

  test("the checklist is kept at the project's checklist paths, apart from its job queue", async () => {
    const asked: { path: string; options: unknown }[] = [];
    const api = createProjectApi((async (path: string, options?: unknown) => {
      asked.push({ path, options });
      return {};
    }) as Call);

    await api.checklist("p/1");
    await api.addCheck("p/1", { text: "Ring the bank", goal: "g 1" });
    await api.changeCheck("p/1", "c 2", { done: true });
    await api.changeCheck("p/1", "c 2", { position: 1.5 });
    await api.removeCheck("p/1", "c 2");

    expect(asked).toEqual([
      { path: "/projects/p%2F1/checklist", options: undefined },
      { path: "/projects/p%2F1/checklist", options: { method: "POST", body: { text: "Ring the bank", goal: "g 1" } } },
      { path: "/projects/p%2F1/checklist/c%202", options: { method: "PATCH", body: { done: true } } },
      { path: "/projects/p%2F1/checklist/c%202", options: { method: "PATCH", body: { position: 1.5 } } },
      { path: "/projects/p%2F1/checklist/c%202", options: { method: "DELETE" } }
    ]);
  });

  test("what a project owns is chosen, saved and deleted at its own paths", async () => {
    const asked: { path: string; options: unknown }[] = [];
    const api = createProjectApi((async (path: string, options?: unknown) => {
      asked.push({ path, options });
      return {};
    }) as Call);

    await api.choosePipeline("p/1", null);
    await api.changePipeline("p/1", "a b", { node: [] });
    await api.removePipeline("p/1", "a b");
    await api.pipeline("p/1", "a b", 2);
    await api.choosePreset("p/1", "mine");
    await api.putPreset("p/1", "a b", { purpose: "x" });
    await api.removePreset("p/1", "a b");

    expect(asked).toEqual([
      { path: "/projects/p%2F1/pipelines", options: { method: "PATCH", body: { default: null } } },
      { path: "/projects/p%2F1/pipelines/a%20b", options: { method: "PUT", body: { node: [] } } },
      { path: "/projects/p%2F1/pipelines/a%20b", options: { method: "DELETE" } },
      { path: "/projects/p%2F1/pipelines/a%20b", options: { query: { version: "2" } } },
      { path: "/projects/p%2F1/presets", options: { method: "PATCH", body: { default: "mine" } } },
      { path: "/projects/p%2F1/presets/a%20b", options: { method: "PUT", body: { purpose: "x" } } },
      { path: "/projects/p%2F1/presets/a%20b", options: { method: "DELETE" } }
    ]);
  });

  test("a picture is put as the file itself and taken away at the project's picture path", async () => {
    const asked: { path: string; options: unknown }[] = [];
    const api = createProjectApi((async (path: string, options?: unknown) => {
      asked.push({ path, options });
      return {};
    }) as Call);
    const file = new File(["png"], "face.png", { type: "image/png" });

    await api.setPicture("p/1", file);
    await api.dropPicture("p/1");

    expect(asked).toEqual([
      { path: "/projects/p%2F1/picture", options: { method: "PUT", body: file } },
      { path: "/projects/p%2F1/picture", options: { method: "DELETE" } }
    ]);
  });

  test("a project's face is its picture through the relay, else the first letter of its name in its own colour", () => {
    // What relayAddress reads off the app, which no app stands here to supply.
    const app = globalThis as unknown as { useAppConfig?: () => unknown; useRuntimeConfig?: () => unknown };
    app.useAppConfig = () => ({ bmoUi: { relayBase: "/relay" } });
    app.useRuntimeConfig = () => ({ app: { baseURL: "/bmo/" } });
    const project = { id: "p 1", name: "Shop", pictureAt: null, color: "teal" } as Project;

    try {
      expect(projectFace(project)).toEqual({ text: "S", alt: "Shop", class: "bg-teal-700 text-white", ui: { fallback: "text-inherit" } });
      expect(projectFace({ ...project, pictureAt: 7 })).toEqual({ src: "/bmo/relay/project/projects/p%201/picture?v=7", alt: "Shop" });
    } finally {
      delete app.useAppConfig;
      delete app.useRuntimeConfig;
    }
  });

  test("a refusal keeps its code and a failure that never landed is unreachable", async () => {
    const refusing = createProjectApi((async () => {
      throw Object.assign(new Error("422"), { status: 422, data: { code: "not-in-project", error: "Include the repository first." } });
    }) as Call);
    const down = createProjectApi((async () => {
      throw new Error("fetch failed");
    }) as Call);

    const refused = await refusing.project("p1").catch((error: unknown) => error);
    const missed = await down.project("p1").catch((error: unknown) => error);

    expect(refused).toBeInstanceOf(Refusal);
    expect((refused as Refusal).code).toBe("not-in-project");
    expect(missed).toBeInstanceOf(Unreachable);
  });

  test("the two word packs hold the same keys", () => {
    expect(keysOf(KO).sort()).toEqual(keysOf(EN).sort());
  });
});
