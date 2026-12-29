import { describe, expect, test } from "bun:test";

import { carriedChange, changedMarks, listRows, listSections, menuActs, openingPick, rowAddress, rowFields, talkLine } from "../app/domain/list";

import { matchFields } from "bmo-ui/shared/search";

import type { ListInput } from "../app/domain/list";
import type { Project, ProjectMark, ProjectTalk } from "../shared/types";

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

const talks = (...moments: [string, number][]): Map<string, ProjectTalk> => new Map(moments.map(([id, at]) => [id, { project: id, at, message: null }]));

const listed = (input: Partial<ListInput>) =>
  listSections({
    own: [],
    member: [],
    unit: [],
    archived: [],
    marks: [],
    talks: new Map(),
    lineOf: (one) => one.description,
    sort: "changed",
    query: "",
    showHidden: false,
    locale: "en",
    ...input
  });

const laid = (input: Partial<ListInput>): [string, string[]][] => listed(input).map((section) => [section.key, section.projects.map((one) => one.id)]);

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
    const own = [project("b", { createdAt: 1 }), project("c", { createdAt: 3 }), project("a", { createdAt: 2 })];

    expect(laid({ own, sort: "changed", talks: talks(["b", 9], ["a", 5]) })).toEqual([["own", ["b", "a", "c"]]]);
    expect(laid({ own, sort: "created" })).toEqual([["own", ["c", "a", "b"]]]);
    expect(laid({ own, sort: "name" })).toEqual([["own", ["a", "b", "c"]]]);
  });

  test("a talk orders each group by its moment, and a change to the project moves nothing", () => {
    const own = [project("quiet", { createdAt: 3 }), project("talked", { createdAt: 1 }), project("edited", { createdAt: 2, changedAt: 99 })];
    const member = [project("older", { createdAt: 1 }), project("newer", { createdAt: 2 })];

    expect(laid({ own, member, talks: talks(["talked", 5], ["older", 7]) })).toEqual([
      ["own", ["talked", "quiet", "edited"]],
      ["member", ["older", "newer"]]
    ]);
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

  test("a search finds a project by its line and by the description the line stands in place of", () => {
    const input = { own: [project("a", { description: "Books" })], lineOf: () => "See you" };

    expect(laid({ ...input, query: "books" })).toEqual([["own", ["a"]]]);
    expect(laid({ ...input, query: "see you" })).toEqual([["own", ["a"]]]);
  });
});

describe("the line under a project's name", () => {
  const described = project("p", { description: "Books" });
  const line = (message: ProjectTalk["message"] | undefined) =>
    talkLine(described, message === undefined ? undefined : { project: "p", at: 1, message }, (kind) => `[${kind}]`);

  test("a search hit in a description the line stands in place of is told apart from one on the row", () => {
    const hit = (line: string) => matchFields(rowFields(described, line, "Description"), "book", "en");

    expect(hit("See you")).toEqual({ shown: false, hidden: { label: "Description", snippet: "Books" } });
    expect(hit("Books")).toEqual({ shown: true, hidden: null });
  });

  test("is the last message's words, else what it carried, else the description", () => {
    expect(line({ words: "Done", carried: { kind: "file", name: "plan.pdf" } })).toBe("Done");
    expect(line({ words: "", carried: { kind: "file", name: "plan.pdf" } })).toBe("plan.pdf");
    expect(line({ words: "", carried: { kind: "picture", name: null } })).toBe("[picture]");
    expect(line({ words: "", carried: null })).toBe("Books");
    expect(line(null)).toBe("Books");
    expect(line(undefined)).toBe("Books");
  });
});

describe("carrying a project", () => {
  const sectionsOf = (own: string[], marks: ProjectMark[], member: string[] = []) =>
    listed({ own: own.map((id) => project(id)), member: member.map((id) => project(id)), marks, sort: "name" });
  const keys = (own: string[], marks: ProjectMark[], member: string[] = []) => listRows(sectionsOf(own, marks, member)).map((row) => row.key);
  const carried = (marks: ProjectMark[], from: number, to: number) => {
    const pinned = sectionsOf(["a", "b", "c", "d"], marks).find((section) => section.key === "pinned")!.projects;

    return carriedChange(pinned, marks, from, to);
  };
  const three = [pin("a", 1), pin("b", 2), pin("c", 4)];

  test("the rows below the pinned title every section but the first and say nothing of an empty side", () => {
    expect(keys(["a", "b"], [pin("a", 1)], ["m"])).toEqual(["title-own", "b", "title-member", "m"]);
    expect(keys(["b"], [], ["m"])).toEqual(["b", "title-member", "m"]);
    expect(keys(["a"], [pin("a", 1)])).toEqual([]);
  });

  test("a pinned project lands between its new neighbours among the pinned", () => {
    expect(carried(three, 2, 1)).toEqual(pin("c", 1.5));
    expect(carried(three, 2, 0)).toEqual(pin("c", 0));
    expect(carried(three, 0, 2)).toEqual(pin("a", 5));
    expect(carried(three, 0, 0)).toBeNull();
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
    expect(menuActs(project("p", { access: "read" }), undefined)).toEqual([["pin", "settings", "hide"]]);
    expect(menuActs(project("p", { access: "edit" }), { pinned: true, hidden: false })).toEqual([["unpin", "settings", "hide"]]);
    expect(menuActs(project("p", { access: "manage" }), undefined)).toEqual([["pin", "rename", "settings", "hide"], ["archive"]]);
    expect(menuActs(project("p"), undefined)).toEqual([["pin", "rename", "settings", "hide"], ["archive"], ["delete"]]);
  });

  test("offers no pin to a hidden or archived project and no new name to an archived one", () => {
    expect(menuActs(project("p"), { pinned: true, hidden: true })).toEqual([["rename", "settings", "unhide"], ["archive"], ["delete"]]);
    expect(menuActs(project("p", { archivedAt: 2 }), undefined)).toEqual([["settings", "hide"], ["restore"], ["delete"]]);
  });
});

describe("the project the bare address opens", () => {
  test("a named project is opened while the list is still read", async () => {
    expect(await openingPick(project("talked"), new Promise(() => {}), () => [])).toBe("talked");
  });

  test("with none named, the first shown once the list is read, the hidden passed over", async () => {
    let sections = listed({});
    const read = Promise.resolve().then(() => {
      sections = listed({
        own: [project("older"), project("newer", { createdAt: 2 }), project("away", { createdAt: 3 })],
        marks: [{ project: "away", pinned: false, hidden: true, position: null }],
        showHidden: true
      });
    });
    expect(await openingPick(null, read, () => sections)).toBe("newer");
  });
});

describe("where a row leads", () => {
  test("the open project's row keeps the address it stands at, any other leads to the project alone", () => {
    const here = { id: "a", fullPath: "/project/a?tab=todos" };

    expect(rowAddress(project("a"), here)).toBe(here.fullPath);
    expect(rowAddress(project("a b"), here)).toBe("/project/a%20b");
  });
});
