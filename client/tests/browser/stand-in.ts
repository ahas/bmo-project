import { changedMarks } from "../../app/domain/list";

import type { ChecklistEntry, Goal, Issue, Item, Project, ProjectMark, Section, Source, StandingSupervisor, Supervisor, SupervisorSettings, Tag, Todo, Worker } from "../../shared/types";

// A stand-in of the project service for the browser tests: the reads the screens make and the writes they press,
// held in memory, so a test drives the screens without the service and the units it calls. The reader owns one
// project with a section, a resolved item and one it may not open, one agent declared for it and one copied into it,
// and two goals with their items. Of its three sources the note answers its find, the drive refuses the reader, as a
// source that will not search for them does, and the artifact one holds documents, a kind with a tab of its own; one item's service is not attached. The project's room holds the
// owner's own supervisor, and a unit's is offered beside it; another person's is not. Every path it does not know
// answers 404.

const AT = Date.UTC(2030, 4, 1);
// A picture of one pixel, answered for every project that has one.
export const PICTURE = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==", "base64");

function project(id: string, name: string): Project {
  return {
    id,
    name,
    description: "Ship the **shop**.",
    icon: "",
    pictureAt: null,
    color: "teal",
    owner: { kind: "person", account: "1" },
    access: "owner",
    room: "77",
    offers: { pipelines: true },
    queue: `project-${id}`,
    standing: { room: "ready", queue: "ready", members: "ready" },
    createdAt: AT,
    changedAt: AT,
    archivedAt: null
  };
}

export const FIRST = project("p1", "Shop launch");

// The context in markdown: a heading, a link, and markup that must not survive the rendering.
export const CONTEXT = [
  "We build a shop.",
  "",
  "## Scope",
  "",
  "- **checkout** first",
  "- the `cart` next",
  "",
  "See [the plan](https://example.com/plan).",
  "",
  "<script>window.attacked = true</script>",
  "",
  '<img src="x" onerror="window.attacked = true">',
  "",
  "[press](javascript:window.attacked=true)"
].join("\n");

// One attached service as `GET /sources` answers it, with the one kind it offers.
function attached(name: string, label: string, kind: string, word: string, tab = false): Source {
  const icon = "i-material-symbols-link";
  return { name, label: { ko: label }, icon, kinds: [{ kind, name: { ko: word }, icon, tab }] };
}

/** Starts the stand-in on a free loopback port; `stop` takes it down. */
export function standIn(): {
  address: string;
  linked: unknown[];
  rested: unknown[];
  followed: unknown[];
  created: unknown[];
  states: unknown[];
  raisedTodo: unknown[];
  supervisorCalls: unknown[];
  checksDone: string[];
  /** Each picture put, as the content type and the bytes the service was handed. */
  pictures: { type: string; bytes: Buffer }[];
  lastTalkedAsked: () => number;
  /** Whether the last-talked project is refused, as a service that broke would. */
  refuseLastTalked: (on: boolean) => void;
  stop: () => void;
} {
  const projects: Project[] = [FIRST];
  // The reader's own marks, one for each project they pinned or hid.
  const marks = new Map<string, ProjectMark>();
  const sections: Section[] = [{ id: "s1", name: "Research", position: 1 }];
  const linked: unknown[] = [];
  /** Every rest the screens wrote, each call's body. */
  const rested: unknown[] = [];
  /** Every return to the global values the screens wrote, each call's body. */
  const followed: unknown[] = [];
  /** What the goals screen pressed: each goal set and changed state, and each job raised. */
  const created: unknown[] = [];
  const states: unknown[] = [];
  const raisedTodo: unknown[] = [];
  const items: Item[] = [
    { id: "i1", source: "note", kind: "note", ref: "n1", why: "The spec", section: "s1", position: 1, addedBy: "1", addedAt: AT, resolved: { state: "ok", title: "Spec note", path: "/note/n1", sharePath: "/note/n1/share" } },
    { id: "i2", source: "drive", kind: "file", ref: "f1", why: "", section: null, position: 2, addedBy: "2", addedAt: AT, resolved: { state: "refused" } },
    { id: "i3", source: "artifact", kind: "artifact", ref: "a1", why: "The launch memo", section: null, position: 3, addedBy: "1", addedAt: AT, resolved: { state: "ok", title: "Launch memo", path: "/artifact/a1" } },
    { id: "i4", source: "theater", kind: "title", ref: "t1", why: "", section: null, position: 4, addedBy: "1", addedAt: AT, resolved: { state: "absent" } }
  ];
  // What waits on the project's people: one question its job put to a person and one check left on a done item.
  const questions = [
    { id: "11", itemId: "102", title: "Checkout", text: "Which card goes first?", choices: ["Visa", "Any"], recommendation: null, state: "open", dueAt: null }
  ];
  const checks = [{ itemId: "101", title: "Sign in", check: "Try the new sign-in form." }];
  /** Each item whose check was marked done. */
  const checksDone: string[] = [];
  const pictures: { type: string; bytes: Buffer }[] = [];
  let lastTalkedAsked = 0;
  let lastTalkedRefused = false;
  const ownedWrites: unknown[] = [];
  let pipelinesStopped = false;
  // One pipeline of the project's own beside a shared one.
  const ownPipelines = [{ name: "own-flow", version: 1 }];
  let chosenPipeline: { name: string; shared: boolean } | null = null;
  const listedPipelines = () => ({ default: chosenPipeline, pipelines: ownPipelines, shared: [{ name: "shared-flow", version: 1 }] });
  const issues: Issue[] = [];
  const tags: Tag[] = [];
  let tagsMade = 0;
  // The queue's items, one under each standing goal and one under none, as bmo-job would hold them.
  const todos: Todo[] = [
    { id: "101", title: "Sign in", state: "done", labels: { goal: "g1" } },
    { id: "102", title: "Checkout", state: "open", labels: { goal: "g1" } },
    { id: "103", title: "Old ledger", state: "done", labels: { goal: "g2" } },
    { id: "104", title: "Wishlist", state: "open", labels: {} }
  ];
  // The project's checklist, one line under the standing goal and one under none, apart from the queue.
  const line = (id: string, text: string, goal: string | null, position: number): ChecklistEntry => ({ id, text, done: false, goal, position, madeBy: "1", madeAt: AT, changedAt: AT });
  const checklist: ChecklistEntry[] = [line("c1", "Ring the bank", "g1", 1), line("c2", "Order boxes", null, 2)];
  let linesMade = checklist.length;
  // The goals, in their members' order, with their states; their items and counts are read off the queue.
  const goals: Omit<Goal, "todos" | "progress">[] = [
    { id: "g1", title: "Release 1.0", why: "The first cut", dueAt: Date.UTC(2030, 5, 1), state: "active", position: 1, setBy: "1", setAt: AT, repositories: ["shop"], issues: [] },
    { id: "g2", title: "Legacy shut", why: "", dueAt: null, state: "done", position: 2, setBy: "1", setAt: AT, repositories: [], issues: [] }
  ];
  const STANDING = (state: string) => state !== "dropped" && state !== "merged";
  const answered = (standing: Omit<Goal, "todos" | "progress">): Goal => {
    const own = todos.filter((one) => one.labels?.goal === standing.id);
    return {
      ...standing,
      todos: own.map((one) => ({ itemId: one.id, title: one.title, state: one.state, tags: one.labels?.tags?.split(",") ?? [] })),
      progress: { done: own.filter((one) => one.state === "done").length, total: own.filter((one) => STANDING(one.state)).length }
    };
  };
  // The owner's own agents: one declared for the project and at rest, so the people view's agent row is driven and
  // its own rest switch is read there and pressed, and one copy of a global seat.
  const workers: Worker[] = [
    { agent: "a1", role: "coder", account: "1", label: "Shop hand", rest: true, overrides: [], mine: true },
    { agent: "a2", role: "scout", account: "1", copiedFrom: "scout-01", label: "Lookout", rest: false, overrides: ["roads", "label"], mine: true }
  ];
  const page = <T>(list: T[]) => ({ items: list, more: false });
  // Every supervisor agency holds, another person's left out of the choices, and those standing in the room.
  const everySupervisor: Supervisor[] = [
    { name: "u1", label: "Mel's helper", icon: "i-material-symbols-face-outline", owner: { kind: "person", account: "1" } },
    { name: "u7", label: "Bo's helper", icon: null, owner: { kind: "person", account: "7" } },
    { name: "team10", label: "Team helper", icon: null, owner: { kind: "unit", unit: "10", name: "Development" } }
  ];
  const inRoom: StandingSupervisor[] = [{ ...everySupervisor[0]!, removable: true, apart: [], own: false, resting: false }];
  const offeredRooms = [{ id: "-100", title: "Weekend group" }];
  const linkedRooms: { id: string; title: string }[] = [];
  // What the project's room sets apart for each supervisor, as the settings routes answer and change it.
  const roomSettings = new Map<string, SupervisorSettings>();
  const offeredModel = { provider: "acme", model: "large" };
  const followingAll = (): SupervisorSettings => ({
    instructions: null,
    model: { supervisor: offeredModel, value: offeredModel },
    effort: { supervisor: "high", value: "high" },
    origins: { instructions: "supervisor", model: "supervisor", effort: "supervisor", skills: "supervisor", mcp: "supervisor" },
    skills: [
      { name: "code-review", builtIn: true, supervisor: true, change: null },
      { name: "meeting-notes", builtIn: false, supervisor: false, change: null }
    ],
    mcp: [{ name: "drive", builtIn: true, supervisor: true, change: null }],
    mayAdd: true
  });
  const apartOf = (name: string): string[] =>
    Object.entries(roomSettings.get(name)?.origins ?? {})
      .filter(([, origin]) => origin === "own")
      .map(([field]) => field);
  /** Every supervisor the people view brought in or took out, as `{ brought }` or `{ takenOut }`. */
  const supervisorCalls: unknown[] = [];

  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(request) {
      const url = new URL(request.url);
      const path = url.pathname;
      // A picture's body is the file's own bytes, so its route is answered before any body is read as JSON.
      const pictured = /^\/projects\/([^/]+)\/picture$/.exec(path);
      if (pictured !== null) {
        const standing = projects.find((one) => one.id === pictured[1]);
        if (request.method === "PUT" && standing !== undefined) {
          const bytes = Buffer.from(await request.arrayBuffer());
          if (!bytes.subarray(0, 4).equals(PICTURE.subarray(0, 4))) return Response.json({ code: "bad-request", error: "Not a picture." }, { status: 400 });
          pictures.push({ type: request.headers.get("content-type") ?? "", bytes });
          standing.pictureAt = Date.now();
          return Response.json(standing);
        }
        if (request.method === "DELETE" && standing !== undefined) {
          standing.pictureAt = null;
          return Response.json(standing);
        }
        if (standing?.pictureAt != null) return new Response(PICTURE, { headers: { "content-type": "image/png" } });
        return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
      }
      const body = request.method === "GET" ? null : ((await request.json().catch(() => null)) as Record<string, unknown> | null);
      const one = /^\/projects\/([^/]+)(\/.*)?$/.exec(path);
      const found = one ? projects.find((standing) => standing.id === one[1]) : undefined;
      const tail = one?.[2] ?? "";

      if (path === "/events") return new Response(new ReadableStream({ start() {} }), { headers: { "content-type": "text/event-stream" } });
      if (path === "/sources") return Response.json(page([attached("note", "Note", "note", "Note"), attached("drive", "Drive", "file", "Drive file"), attached("artifact", "Artifact", "artifact", "Document", true)]));
      if (path === "/sources/note/find") {
        const q = (url.searchParams.get("q") ?? "").toLowerCase();
        const notes = [
          { ref: "n1", title: "Shop spec" },
          { ref: "n2", title: "Launch plan" }
        ];
        return Response.json({ items: notes.filter((note) => note.title.toLowerCase().includes(q)) });
      }
      // A source that answers the reader and turns them away, told apart from one that never answers.
      if (path === "/sources/drive/find") {
        return Response.json({ code: "forbidden", error: "The drive does not search for you." }, { status: 403 });
      }
      if (path.startsWith("/sources/")) return Response.json({ items: [] });
      if (path.startsWith("/choices/")) {
        const choices: Record<string, { value: string; label: string; description: string | null }[]> = {
          roles: [
            { value: "coder", label: "Coder", description: "Writes code" },
            { value: "scout", label: "Scout", description: "Looks first" }
          ],
          models: [{ value: "model-a", label: "model-a", description: "registered" }],
          rooms: offeredRooms.filter((room) => !linkedRooms.some((linked) => linked.id === room.id)).map((room) => ({ value: room.id, label: room.title, description: null }))
        };
        const q = (url.searchParams.get("q") ?? "").toLowerCase();
        const kind = path.slice("/choices/".length);
        return Response.json(page((choices[kind] ?? []).filter((choice) => choice.label.toLowerCase().includes(q))));
      }
      if (path === "/projects" && request.method === "GET") {
        const group = url.searchParams.get("group");
        const archived = url.searchParams.get("archived") === "true";
        return Response.json(page(archived || (group !== null && group !== "own") ? [] : projects));
      }
      // The project whose room spoke last: the first, as the stand-in's room holds the only talk.
      if (path === "/projects/last-talked") {
        lastTalkedAsked += 1;
        if (lastTalkedRefused) return Response.json({ code: "forbidden", error: "Refused." }, { status: 403 });
        return Response.json({ project: FIRST, talkedAt: AT });
      }
      if (path === "/projects/marks") return Response.json(page([...marks.values()]));
      if (path === "/projects" && request.method === "POST") {
        // A room of its own, so a switch to it moves the room's frame.
        const made = { ...project(`p${projects.length + 1}`, String(body?.name ?? "")), room: String(100 + projects.length) };
        projects.unshift(made);
        return Response.json(made, { status: 201 });
      }
      if (found === undefined) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
      if (tail === "") return Response.json(found);
      if (tail === "/marks" && request.method === "PUT") {
        const position = typeof body?.position === "number" ? body.position : null;
        const change = { project: found.id, pinned: body?.pinned === true, hidden: body?.hidden === true, position };
        const kept = changedMarks([...marks.values()], change).find((one) => one.project === found.id);
        if (kept !== undefined) marks.set(found.id, kept);
        else marks.delete(found.id);
        return Response.json(kept ?? { ...change, position: null });
      }
      const owned = /^\/pipelines(?:\/([^/]+))?$/.exec(tail);
      if (owned !== null) {
        const [, name] = owned;
        if (request.method !== "GET") ownedWrites.push({ method: request.method, path: tail, body });
        if (pipelinesStopped) return Response.json({ code: "unreachable", error: "No answer." }, { status: 502 });
        if (request.method === "PATCH") chosenPipeline = typeof body?.default === "string" ? { name: body.default, shared: !ownPipelines.some((one) => one.name === body.default) } : null;
        if (request.method === "DELETE") {
          ownPipelines.splice(ownPipelines.findIndex((one) => one.name === name), 1);
          return new Response(null, { status: 204 });
        }
        return Response.json(listedPipelines());
      }
      if (tail === "/context") return Response.json({ text: CONTEXT, version: 1, writtenBy: "1", writtenAt: AT });
      if (tail === "/goals" && request.method === "POST") {
        const made = {
          id: `g${goals.length + 1}`,
          title: String(body?.title ?? ""),
          why: String(body?.why ?? ""),
          dueAt: typeof body?.dueAt === "number" ? body.dueAt : null,
          state: "planned" as const,
          position: goals.length + 1,
          setBy: "1",
          setAt: AT,
          repositories: (body?.repositories as string[] | undefined) ?? [],
          issues: []
        };
        goals.push(made);
        created.push(made);
        return Response.json(answered(made), { status: 201 });
      }
      if (tail === "/goals") {
        return Response.json(page(goals.map(answered)));
      }
      const oneGoal = /^\/goals\/([^/]+)$/.exec(tail);
      if (oneGoal !== null && request.method === "PATCH") {
        const standing = goals.find((one) => one.id === oneGoal[1]);
        if (standing === undefined) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        if (typeof body?.state === "string") {
          standing.state = body.state as Goal["state"];
          states.push({ id: standing.id, state: body.state });
        }
        return Response.json(answered(standing));
      }
      const oneCheck = /^\/checklist(?:\/([^/]+))?$/.exec(tail);
      if (oneCheck !== null) {
        const id = oneCheck[1];
        if (id === undefined && request.method === "GET") return Response.json(page([...checklist].sort((a, b) => a.position - b.position)));
        if (id === undefined && request.method === "POST") {
          linesMade += 1;
          const position = Math.max(0, ...checklist.map((held) => held.position)) + 1;
          const made = line(`c${linesMade}`, String(body?.text ?? ""), typeof body?.goal === "string" ? body.goal : null, position);
          checklist.push(made);
          return Response.json(made, { status: 201 });
        }
        const at = checklist.findIndex((held) => held.id === id);
        if (at < 0) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        if (request.method === "DELETE") {
          checklist.splice(at, 1);
          return new Response(null, { status: 204 });
        }
        const standing = checklist[at]!;
        if (typeof body?.done === "boolean") standing.done = body.done;
        if (typeof body?.position === "number") standing.position = body.position;
        return Response.json(standing);
      }
      if (tail === "/todos" && request.method === "POST") {
        const made: Todo = {
          id: `t${todos.length + 1}`,
          title: String(body?.title ?? ""),
          state: "draft",
          labels: typeof body?.goal === "string" ? { goal: body.goal } : {}
        };
        todos.push(made);
        raisedTodo.push(body);
        return Response.json(made, { status: 201 });
      }
      const oneTag = /^\/tags(?:\/([^/]+))?$/.exec(tail);
      if (oneTag !== null) {
        const id = oneTag[1];
        if (request.method === "GET") return Response.json(page(tags));
        const standing = tags.find((one) => one.id === id);
        if (id !== undefined && standing === undefined) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        if (request.method === "DELETE") {
          tags.splice(tags.indexOf(standing!), 1);
          return new Response(null, { status: 204 });
        }
        const name = String(body?.name ?? "");
        if (tags.some((one) => one !== standing && one.name.toLowerCase() === name.toLowerCase())) {
          return Response.json({ code: "duplicate-tag", error: "The name stands." }, { status: 422 });
        }
        const fields = { name, description: String(body?.description ?? ""), color: body?.color as Tag["color"] };
        if (standing !== undefined) return Response.json(Object.assign(standing, fields));
        tagsMade += 1;
        const made: Tag = { id: `g-${tagsMade}`, ...fields, position: tagsMade };
        tags.push(made);
        return Response.json(made, { status: 201 });
      }
      if (tail === "/notices") return Response.json({ questions, checks });
      const checkDone = /^\/notices\/checks\/([^/]+)$/.exec(tail);
      if (checkDone !== null && request.method === "DELETE") {
        const at = checks.findIndex((one) => one.itemId === checkDone[1]);
        if (at < 0) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        checks.splice(at, 1);
        checksDone.push(checkDone[1]!);
        return new Response(null, { status: 204 });
      }
      if (tail === "/open") return Response.json({ brief: { text: "" }, sections, items });
      if (tail === "/items" && request.method === "POST") {
        linked.push(body);
        return Response.json({ id: "i9", ...body }, { status: 201 });
      }
      if (tail === "/issues" && request.method === "POST") {
        const raised: Issue = {
          id: `x${issues.length + 1}`,
          number: issues.length + 1,
          title: String(body?.title ?? ""),
          body: "",
          state: "open",
          severity: (body?.severity as Issue["severity"]) ?? "normal",
          labels: [],
          raisedBy: "1",
          raisedAt: AT,
          assignee: null,
          goal: typeof body?.goal === "string" ? body.goal : null,
          items: [],
          tags: [],
          todos: []
        };
        issues.unshift(raised);
        return Response.json(raised, { status: 201 });
      }
      if (tail === "/issues") return Response.json(page(issues));
      const oneIssue = /^\/issues\/([^/]+)(\/comments)?$/.exec(tail);
      if (oneIssue !== null) {
        const standing = issues.find((one) => one.id === oneIssue[1]);
        if (standing === undefined) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        if (oneIssue[2] !== undefined && request.method === "POST") {
          const made = { id: `m${(standing.comments?.length ?? 0) + 1}`, body: String(body?.body ?? ""), by: "1", at: AT };
          standing.comments = [...(standing.comments ?? []), made];
          return Response.json(made, { status: 201 });
        }
        if (request.method === "PATCH") {
          if (typeof body?.state === "string") standing.state = body.state as Issue["state"];
          if ("goal" in (body ?? {})) standing.goal = typeof body?.goal === "string" ? body.goal : null;
          if (Array.isArray(body?.tags)) standing.tags = body.tags.map(String);
        }
        return Response.json({ ...standing, comments: standing.comments ?? [] });
      }
      if (tail === "/todos") {
        const under = url.searchParams.get("goal");
        const kept = under === "none" ? todos.filter((one) => one.labels?.goal === undefined) : todos;
        return Response.json(page(kept));
      }
      if (tail === "/members") return Response.json(page([{ account: "1", permission: "owner", own: "owner", via: [] }]));
      if (tail === "/workers" && request.method === "POST") {
        const role = String(body?.role ?? "");
        const made: Worker = { agent: `${role}-new`, role, account: "1", label: `${role}-new`, rest: false, overrides: [], mine: true };
        workers.push(made);
        return Response.json(made, { status: 201 });
      }
      if (tail === "/workers") return Response.json(page(workers));
      if (tail === "/own-supervisors/choices")
        return Response.json({
          providers: [{ provider: "acme", models: [{ id: "large", efforts: [null, "high"], inService: true }] }],
          skills: [{ name: "code-review", builtIn: true }],
          mcp: [{ name: "drive", builtIn: true }],
          capabilities: ["web.read", "documents.file"],
          unlimited: ["web.read", "documents.file"]
        });
      if (tail === "/own-supervisors" && request.method === "POST") {
        const made = { name: "room-1", label: String(body?.label ?? ""), icon: null, owner: { kind: "person" as const, account: "1" } };
        supervisorCalls.push({ made: body });
        inRoom.push({ ...made, removable: false, apart: [], own: true, resting: false });
        return Response.json({ supervisor: made }, { status: 201 });
      }
      const ownOne = /^\/own-supervisors\/([^/]+)$/.exec(tail);
      if (ownOne !== null && request.method === "DELETE") {
        supervisorCalls.push({ deleted: ownOne[1] });
        inRoom.splice(inRoom.findIndex((one) => one.name === ownOne[1]), 1);
        return new Response(null, { status: 204 });
      }
      if (tail === "/linked-rooms") return Response.json(page(linkedRooms));
      const linking = /^\/linked-rooms\/([^/]+)$/.exec(tail);
      if (linking !== null) {
        const at = linkedRooms.findIndex((room) => room.id === linking[1]);
        if (at >= 0) linkedRooms.splice(at, 1);
        if (request.method === "PUT") linkedRooms.push(...offeredRooms.filter((room) => room.id === linking[1]));
        return new Response(null, { status: 204 });
      }
      if (tail === "/room/supervisor-choices") return Response.json(page(everySupervisor.filter((one) => one.name !== "u7")));
      if (tail === "/room/supervisors" && request.method === "POST") {
        const chosen = everySupervisor.find((one) => one.name === body?.supervisor);
        if (chosen === undefined) return Response.json({ code: "unknown-supervisor", error: "No such supervisor." }, { status: 404 });
        supervisorCalls.push({ brought: chosen.name });
        inRoom.push({ ...chosen, removable: true, apart: [], own: false, resting: false });
        return Response.json({ supervisors: inRoom.map((one) => one.name) });
      }
      if (tail === "/room/supervisors") return Response.json(page(inRoom.map((one) => ({ ...one, apart: apartOf(one.name) }))));
      const set = /^\/room\/supervisors\/([^/]+)\/settings(\/models)?$/.exec(tail);
      if (set !== null) {
        const name = decodeURIComponent(set[1]!);
        if (set[2] !== undefined)
          return Response.json({
            providers: [{ provider: "acme", unread: null, models: [{ id: "large", efforts: [null, "low", "high"] }, { id: "small", efforts: [null, "low"] }] }]
          });
        const held = roomSettings.get(name) ?? followingAll();
        if (request.method === "DELETE") {
          roomSettings.delete(name);
          return new Response(null, { status: 204 });
        }
        if (request.method === "PATCH") {
          const own = (field: keyof SupervisorSettings["origins"], value: unknown) => (held.origins[field] = value === null ? "supervisor" : "own");
          if ("instructions" in body) {
            held.instructions = body.instructions;
            own("instructions", body.instructions);
          }
          if ("model" in body) {
            held.model = { ...held.model, value: body.model === null ? held.model.supervisor : { provider: body.provider, model: body.model } };
            own("model", body.model);
          }
          if ("effort" in body) {
            held.effort.value = body.effort ?? held.effort.supervisor;
            own("effort", body.effort);
          }
          for (const kind of ["skills", "mcp"] as const) {
            if (!(kind in body)) continue;
            const named = (list: { name: string }[] | undefined, item: { name: string }) => list?.some((one) => one.name === item.name) === true;
            for (const item of held[kind]) item.change = named(body[kind]?.added, item) ? "added" : named(body[kind]?.removed, item) ? "removed" : null;
            own(kind, body[kind]);
          }
          roomSettings.set(name, held);
        }
        return Response.json(held);
      }
      const leaving = /^\/room\/supervisors\/([^/]+)$/.exec(tail);
      if (leaving !== null && request.method === "DELETE") {
        const at = inRoom.findIndex((one) => one.name === decodeURIComponent(leaving[1]!));
        if (at < 0) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        supervisorCalls.push({ takenOut: inRoom[at]!.name });
        inRoom.splice(at, 1);
        return Response.json({ supervisors: inRoom.map((one) => one.name) });
      }
      const resting = /^\/workers\/([^/]+)$/.exec(tail);

      if (resting !== null && request.method === "DELETE") {
        const at = workers.findIndex((one) => one.agent === resting[1]);
        if (at < 0) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        workers.splice(at, 1);
        return new Response(null, { status: 204 });
      }

      if (resting !== null && request.method === "PATCH") {
        const worker = workers.find((one) => one.agent === resting[1]);

        if (worker === undefined) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        if (Array.isArray(body?.follow)) {
          followed.push(body);
          worker.overrides = worker.overrides.filter((one) => !body.follow.includes(one));
          return Response.json(null);
        }
        rested.push(body);
        worker.rest = body?.rest === true;

        return Response.json(null);
      }

      if (["/units", "/repositories"].includes(tail)) return Response.json(page([]));

      return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
    }
  });

  return {
    address: `http://127.0.0.1:${server.port}`,
    linked,
    rested,
    followed,
    created,
    states,
    raisedTodo,
    supervisorCalls,
    checksDone,
    pictures,
    lastTalkedAsked: () => lastTalkedAsked,
    refuseLastTalked: (on) => {
      lastTalkedRefused = on;
    },
    ownedWrites,
    stopPipelines: (on) => {
      pipelinesStopped = on;
    },
    stop: () => void server.stop(true)
  };
}
