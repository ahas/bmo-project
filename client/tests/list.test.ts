import { describe, expect, test } from "bun:test";

import { listSections, menuActs, openingPick } from "../app/domain/list";

import type { ListInput } from "../app/domain/list";
import type { Project } from "../shared/types";

// Where each project stands in its reader's list under their marks, sort and search, and what a row's menu offers.

function project(id: string, over: Partial<Project> = {}): Project {
  return {
    id,
    name: id,
    description: "",
    icon: "",
    pictureAt: null,
    color: "teal",
    owner: { kind: "person", account: "1" },
    access: "owner",
    room: null,
    queue: `project-${id}`,
    offers: { pipelines: false },
    standing: { room: "ready", queue: "ready", members: "ready" },
    createdAt: 1,
    changedAt: 1,
    archivedAt: null,
    ...over
  };
}

const laid = (input: Partial<ListInput>): [string, string[]][] =>
  listSections({ own: [], member: [], unit: [], archived: [], marks: [], sort: "changed", query: "", showHidden: false, locale: "en", ...input }).map(
    (section) => [section.key, section.projects.map((one) => one.id)]
  );

describe("the project list", () => {
  test("a hidden project stands among the hidden alone, and only while they are shown", () => {
    const input = {
      own: [project("plain"), project("pinned"), project("both")],
      member: [project("joined")],
      archived: [project("kept", { archivedAt: 2 }), project("put-away", { archivedAt: 2 })],
      marks: [
        { project: "pinned", pinned: true, hidden: false },
        { project: "both", pinned: true, hidden: true },
        { project: "kept", pinned: true, hidden: false },
        { project: "put-away", pinned: false, hidden: true }
      ]
    };
    const open: [string, string[]][] = [
      ["pinned", ["pinned"]],
      ["own", ["plain"]],
      ["member", ["joined"]]
    ];

    expect(laid(input)).toEqual([...open, ["archived", ["kept"]]]);
    expect(laid({ ...input, showHidden: true })).toEqual([...open, ["hidden", ["both", "put-away"]], ["archived", ["kept"]]]);
  });

  test("each sort orders a section its own way", () => {
    const own = [
      project("b", { changedAt: 3, createdAt: 1 }),
      project("c", { changedAt: 2, createdAt: 3 }),
      project("a", { changedAt: 1, createdAt: 2 })
    ];

    expect(laid({ own, sort: "changed" })).toEqual([["own", ["b", "c", "a"]]]);
    expect(laid({ own, sort: "created" })).toEqual([["own", ["c", "a", "b"]]]);
    expect(laid({ own, sort: "name" })).toEqual([["own", ["a", "b", "c"]]]);
  });

  test("a search reads names and descriptions and leaves no empty section", () => {
    const input = { own: [project("Shop")], unit: [project("other", { description: "The shop's books" })], member: [project("ledger")] };

    expect(laid({ ...input, query: "shop" })).toEqual([
      ["own", ["Shop"]],
      ["unit", ["other"]]
    ]);
    expect(laid({ ...input, query: " " })).toHaveLength(3);
  });
});

describe("a row's menu", () => {
  test("offers what the reader's permission reaches, deleting to the owner alone", () => {
    expect(menuActs(project("p", { access: "read" }), undefined)).toEqual([["pin", "hide"]]);
    expect(menuActs(project("p", { access: "edit" }), { pinned: true, hidden: false })).toEqual([["unpin", "hide"]]);
    expect(menuActs(project("p", { access: "manage" }), undefined)).toEqual([["pin", "rename", "hide"], ["archive"]]);
    expect(menuActs(project("p"), undefined)).toEqual([["pin", "rename", "hide"], ["archive"], ["delete"]]);
  });

  test("offers no pin to a hidden or archived project and no new name to an archived one", () => {
    expect(menuActs(project("p"), { pinned: true, hidden: true })).toEqual([["rename", "unhide"], ["archive"], ["delete"]]);
    expect(menuActs(project("p", { archivedAt: 2 }), undefined)).toEqual([["hide"], ["restore"], ["delete"]]);
  });
});

describe("the project the bare address opens", () => {
  test("a named project is opened while the list is still read", async () => {
    expect(await openingPick(project("talked"), new Promise(() => {}), () => [])).toBe("talked");
  });

  test("with none named, the first shown once the list is read, the hidden passed over", async () => {
    let sections = listSections({ own: [], member: [], unit: [], archived: [], marks: [], sort: "changed", query: "", showHidden: false, locale: "en" });
    const read = Promise.resolve().then(() => {
      sections = listSections({
        own: [project("older"), project("newer", { changedAt: 2 }), project("away", { changedAt: 3 })],
        member: [],
        unit: [],
        archived: [],
        marks: [{ project: "away", pinned: false, hidden: true }],
        sort: "changed",
        query: "",
        showHidden: true,
        locale: "en"
      });
    });
    expect(await openingPick(null, read, () => sections)).toBe("newer");
  });
});
