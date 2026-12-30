import { describe, expect, test } from "bun:test";
import { Refusal, Unreachable } from "bmo-ui/app/domain/relay-failure";

import { createProjectApi } from "../app/domain/api";
import { EN, PACKS, keysOf, shipped, word } from "./words";

import type { Call } from "bmo-ui/app/domain/relay-failure";

// The screens' calls go to the paths the service writes, each segment encoded; a refusal is told from a call that
// never landed; and every console
// language has a word pack with English's keys and placeholders.

describe("the project api", () => {
  test("a call goes to the service's own path with its segments encoded", async () => {
    const asked: { path: string; options: unknown }[] = [];
    const call = (async (path: string, options?: unknown) => {
      asked.push({ path, options });
      return {};
    }) as Call;
    const api = createProjectApi(call);

    await api.unlink("p/1", "i 2");
    await api.raiseTodo("p1", { title: "T", goalText: "B", role: "coder" });

    expect(asked[0]).toEqual({ path: "/projects/p%2F1/items/i%202", options: { method: "DELETE" } });
    expect(asked[1]?.path).toBe("/projects/p1/todos");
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

    expect(asked).toEqual([
      { path: "/projects/p%2F1/pipelines", options: { method: "PATCH", body: { default: null } } },
      { path: "/projects/p%2F1/pipelines/a%20b", options: { method: "PUT", body: { node: [] } } },
      { path: "/projects/p%2F1/pipelines/a%20b", options: { method: "DELETE" } },
      { path: "/projects/p%2F1/pipelines/a%20b", options: { query: { version: "2" } } }
    ]);
  });

  test("a room is linked and unlinked at the project's own path", async () => {
    const asked: { path: string; options: unknown }[] = [];
    const api = createProjectApi((async (path: string, options?: unknown) => {
      asked.push({ path, options });
      return {};
    }) as Call);

    await api.linkRoom("p/1", "-100");
    await api.unlinkRoom("p/1", "-100");

    expect(asked).toEqual([
      { path: "/projects/p%2F1/linked-rooms/-100", options: { method: "PUT" } },
      { path: "/projects/p%2F1/linked-rooms/-100", options: { method: "DELETE" } }
    ]);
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

  test("every console language has a pack with the keys and placeholders of English", () => {
    const marks = (text: unknown) => String(text).match(/\{\w+\}/g)?.sort() ?? [];

    expect(shipped().sort()).toEqual(Object.keys(PACKS).sort());

    for (const [language, pack] of Object.entries(PACKS)) {
      expect([language, keysOf(pack).sort()]).toEqual([language, keysOf(EN).sort()]);

      for (const key of keysOf(EN)) expect([language, key, marks(word(pack, key))]).toEqual([language, key, marks(word(EN, key))]);
    }
  });
});
