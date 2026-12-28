import { describe, expect, test } from "bun:test";

import { carriedChange, changedMarks, listRows, listSections, menuActs, keptGoal, openingPick, rowAddress } from "../app/domain/list";

import type { ListInput } from "../app/domain/list";
import type { Project, ProjectMark } from "../shared/types";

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

const pin = (id: string, position: number): ProjectMark => ({ project: id, pinned: true, hidden: false, position });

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
        pin("pinned", 1),
        { ...pin("both", 2), hidden: true },
        pin("kept", 3),
        { project: "put-away", pinned: false, hidden: true, position: null }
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

  test("the pinned keep the reader's own order under every sort and search", () => {
    const own = [
      project("b", { changedAt: 3, createdAt: 1 }),
      project("c", { changedAt: 2, createdAt: 3 }),
      project("a", { changedAt: 1, createdAt: 2 })
    ];
    const marks = [pin("a", 0), pin("b", 2), pin("c", 1)];
    const searched = { own: [project("x-a"), project("x-b")], marks: [pin("x-a", 2), pin("x-b", 1)], query: "x" };

    for (const sort of ["changed", "created", "name"] as const) expect(laid({ own, marks, sort })).toEqual([["pinned", ["a", "c", "b"]]]);
    expect(laid({ ...searched, sort: "name" })).toEqual([["pinned", ["x-b", "x-a"]]]);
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

describe("carrying a project", () => {
  const sectionsOf = (own: string[], marks: ProjectMark[], member: string[] = []) =>
    listSections({
      own: own.map((id) => project(id)),
      member: member.map((id) => project(id)),
      unit: [],
      archived: [],
      marks,
      sort: "name",
      query: "",
      showHidden: false,
      locale: "en"
    });
  const keys = (rows: ReturnType<typeof listRows>) => rows.map((row) => row.key);
  const carried = (own: string[], marks: ProjectMark[], key: string, to: number) => {
    const rows = listRows(sectionsOf(own, marks), true);

    return carriedChange(rows, marks, keys(rows).indexOf(key), to);
  };
  const three = [pin("a", 1), pin("b", 2), pin("c", 4)];

  test("the rows keep the titles that part them and a line for a side that holds none", () => {
    expect(keys(listRows(sectionsOf(["a", "b"], [pin("a", 1)], ["m"]), true))).toEqual(["a", "title-own", "b", "title-member", "m"]);
    expect(keys(listRows(sectionsOf(["b"], []), true))).toEqual(["pinned-none", "title-own", "b"]);
    expect(keys(listRows(sectionsOf(["a"], [pin("a", 1)]), true))).toEqual(["a", "rest-none"]);
    expect(keys(listRows(sectionsOf(["b"], [], ["m"]), false))).toEqual(["b", "title-member", "m"]);
  });

  test("among the pinned it lands between its neighbours", () => {
    const own = ["a", "b", "c", "d"];

    expect(carried(own, three, "c", 1)).toEqual(pin("c", 1.5));
    expect(carried(own, three, "c", 0)).toEqual(pin("c", 0));
    expect(carried(own, three, "a", 2)).toEqual(pin("a", 5));
    expect(carried(own, three, "a", 0)).toBeNull();
  });

  test("into the pinned it is pinned where it lands and out of them it is let go", () => {
    const own = ["a", "b", "c", "d", "e"];

    expect(carried(own, three, "d", 2)).toEqual(pin("d", 3));
    expect(carried(own, three, "e", 3)).toEqual(pin("e", 5));
    expect(carried(own, three, "a", 3)).toEqual({ project: "a", pinned: false, hidden: false });
  });

  test("with none pinned it takes no position of its own, and with all pinned one can still be let go", () => {
    const unplaced = { project: "e", pinned: true, hidden: false };

    expect(carried(["d", "e"], [], "e", 0)).toEqual(unplaced);
    expect(carried(["d", "e"], [], "e", 1)).toEqual(unplaced);
    expect(carried(["a", "b"], [pin("a", 1), pin("b", 2)], "a", 2)).toEqual({ project: "a", pinned: false, hidden: false });
  });

  test("between the unpinned, or by a line that is no project, nothing changes", () => {
    expect(carried(["a", "d", "e"], [pin("a", 1)], "e", 2)).toBeNull();
    expect(carried(["d", "e"], [], "title-own", 0)).toBeNull();
  });

  test("a change is held as the service keeps it", () => {
    const marks = [pin("a", -2), { ...pin("b", -1), hidden: true }];
    const held = (project: string, pinned: boolean, hidden: boolean, position?: number) =>
      changedMarks(marks, { project, pinned, hidden, position }).find((mark) => mark.project === project);

    expect(held("c", true, false)).toEqual(pin("c", 0));
    expect(held("a", true, true)).toEqual({ ...pin("a", -2), hidden: true });
    expect(held("a", true, false, 0)).toEqual(pin("a", 0));
    expect(held("b", false, true)).toEqual({ project: "b", pinned: false, hidden: true, position: null });
    expect(held("a", false, false)).toBeUndefined();
    expect(changedMarks([], { project: "c", pinned: true, hidden: false })).toEqual([pin("c", 1)]);
    expect(marks).toEqual([pin("a", -2), { ...pin("b", -1), hidden: true }]);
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
        marks: [{ project: "away", pinned: false, hidden: true, position: null }],
        sort: "changed",
        query: "",
        showHidden: true,
        locale: "en"
      });
    });
    expect(await openingPick(null, read, () => sections)).toBe("newer");
  });
});

describe("where a row leads", () => {
  const elsewhere = { id: "", fullPath: "/project" };

  test("the open project's row keeps the address it stands at", () => {
    const here = { id: "a", fullPath: "/project/a?goal=g1&tab=goals" };
    expect(rowAddress(project("a"), here, { id: "a", goal: "g2" })).toBe(here.fullPath);
  });

  test("the last open project's row leads back to the goal chosen in it", () => {
    expect(rowAddress(project("a b"), elsewhere, { id: "a b", goal: "g&1" })).toBe("/project/a%20b?goal=g%261");
  });

  test("any other row leads to the project alone", () => {
    expect(rowAddress(project("a b"), elsewhere, null)).toBe("/project/a%20b");
    expect(rowAddress(project("b"), elsewhere, { id: "a", goal: "g1" })).toBe("/project/b");
    expect(rowAddress(project("a"), elsewhere, { id: "a", goal: "" })).toBe("/project/a");
  });
});

describe("a goal the address lost", () => {
  const before = { id: "a", goal: "g1" };

  test("is put back while the same project stays open", () => {
    expect(keptGoal(before, { id: "a", goal: "" })).toBe("g1");
  });

  test("is not carried to another project", () => {
    expect(keptGoal(before, { id: "b", goal: "" })).toBeNull();
  });

  test("gives way to the goal a link names", () => {
    expect(keptGoal(before, { id: "a", goal: "g2" })).toBeNull();
  });
});

