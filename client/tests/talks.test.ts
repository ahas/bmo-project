import { describe, expect, test } from "bun:test";

import { useTalks } from "../app/composables/useTalks";

import type { ListPage, ProjectTalk } from "../shared/types";

// Which talks are read as rooms are heard from, and what stands of them after each read.

const talk = (project: string, at: number): ProjectTalk => ({ project, at, message: null });

// A service whose every read waits for the test to answer or refuse it.
function service() {
  const reads: { project: string | undefined; answer: (items: ProjectTalk[]) => void; refuse: () => void }[] = [];
  let asked = (): void => {};
  const read = (project?: string): Promise<ListPage<ProjectTalk>> =>
    new Promise((resolve, reject) => {
      reads.push({ project, answer: (items) => resolve({ items, more: false }), refuse: () => reject(new Error("unreachable")) });
      asked();
    });
  const nextRead = (): Promise<void> => new Promise((resolve) => (asked = resolve));

  return { reads, read, nextRead };
}

const settled = (): Promise<void> => new Promise((resolve) => setImmediate(resolve));

describe("the talks of the list", () => {
  test("projects heard of together are read as all, one heard of alone by itself", async () => {
    const { reads, read, nextRead } = service();
    const { heard } = useTalks(read, 1);

    let next = nextRead();
    heard("a");
    heard("b");
    await next;
    reads[0]!.answer([]);

    next = nextRead();
    heard("a");
    heard("a");
    await next;
    reads[1]!.answer([]);

    expect(reads.map((one) => one.project)).toEqual([undefined, "a"]);
  });

  test("a project answered no talk loses the one it had, and the others keep theirs", async () => {
    const { reads, read, nextRead } = service();
    const { talks, readAll, heard } = useTalks(read, 1);
    const first = readAll();
    await settled();
    reads[0]!.answer([talk("a", 1), talk("b", 2)]);
    await first;

    const next = nextRead();
    heard("a");
    await next;
    reads[1]!.answer([]);
    await settled();

    expect([...talks.value.keys()]).toEqual(["b"]);
  });

  test("what is asked while a read runs is read after it, and a failed read keeps what stood", async () => {
    const { reads, read } = service();
    const { talks, readAll } = useTalks(read);
    const first = readAll();
    await settled();
    const second = readAll();
    const third = readAll();
    await settled();
    expect(reads).toHaveLength(1);

    reads[0]!.answer([talk("a", 1)]);
    await first;
    await settled();
    expect(reads).toHaveLength(2);
    reads[1]!.refuse();
    await Promise.all([second, third]);

    expect([...talks.value.values()]).toEqual([talk("a", 1)]);
  });
});
