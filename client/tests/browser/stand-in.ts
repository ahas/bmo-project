import type { ChecklistEntry, Goal, Issue, Item, Project, Section, StandingSupervisor, Supervisor, Tag, Todo, Worker } from "../../shared/types";

// A stand-in of the project service for the browser tests: the reads the screens make and the writes they press,
// held in memory, so a test drives the screens without the service and the units it calls. The reader owns one
// project with a section, a resolved item and one it may not open, one agent declared for it and one copied into it,
// and two goals with their items, and may edit another person's project, listed as shared with them. Of its three sources the note
// answers its find, the drive refuses the reader, as a source that will not search for them does, and the artifact
// one holds documents. The project's room holds the owner's own supervisor, and three more are offered: another
// person's and a unit's. Every path it does not know answers 404.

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
    offers: { pipelines: true, presets: true },
    queue: `project-${id}`,
    standing: { room: "ready", queue: "ready", members: "ready" },
    createdAt: AT,
    changedAt: AT,
    archivedAt: null
  };
}

export const FIRST = project("p1", "Shop launch");
// Another person's project the reader may edit, answered to the list's member group alone.
export const SHARED: Project = { ...project("p2", "Partner shop"), owner: { kind: "person", account: "7" }, access: "edit" };

// The context in markdown: each element the overview draws, a code line and a table wider than a phone, and markup
// that must not survive the rendering.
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
  "```",
  `run ${"--a-very-long-flag ".repeat(12)}`,
  "```",
  "",
  `| ${"column | ".repeat(8)}`,
  `| ${"--- | ".repeat(8)}`,
  `| ${"value | ".repeat(8)}`,
  "",
  "<script>window.attacked = true</script>",
  "",
  '<img src="x" onerror="window.attacked = true">',
  "",
  "[press](javascript:window.attacked=true)"
].join("\n");

/** Starts the stand-in on a free loopback port; `stop` takes it down. */
export function standIn(): {
  address: string;
  linked: unknown[];
  rested: unknown[];
  followed: unknown[];
  created: unknown[];
  states: unknown[];
  removed: unknown[];
  raisedTodo: unknown[];
  supervisorCalls: unknown[];
  checksDone: string[];
  /** Each picture put, as the content type and the bytes the service was handed. */
  pictures: { type: string; bytes: Buffer }[];
  lastTalkedAsked: () => number;
  /** Whether the last-talked project is refused, as a service that broke would. */
  refuseLastTalked: (on: boolean) => void;
  /** Whether the list of projects is answered empty, as to a reader with none. */
  emptyProjects: (on: boolean) => void;
  /** Holds the read of one project unanswered until the returned release is called, which may refuse it. */
  holdProject: (id: string) => (refused?: boolean) => void;
  /** Each write made to what a project owns, as its method, path and body. */
  ownedWrites: unknown[];
  /** Whether the pipeline service is answered as one that stopped. */
  stopPipelines: (on: boolean) => void;
  stop: () => void;
} {
  const projects: Project[] = [FIRST];
  const sections: Section[] = [{ id: "s1", name: "Research", position: 1 }];
  const linked: unknown[] = [];
  /** Every rest the screens wrote, each call's body. */
  const rested: unknown[] = [];
  /** Every return to the global values the screens wrote, each call's body. */
  const followed: unknown[] = [];
  /** What the goals screen pressed: each goal set, changed state and taken out, and each job raised. */
  const created: unknown[] = [];
  const states: unknown[] = [];
  const removed: unknown[] = [];
  const raisedTodo: unknown[] = [];
  const items: Item[] = [
    { id: "i1", source: "note", kind: "note", ref: "n1", why: "The spec", section: "s1", position: 1, addedBy: "1", addedAt: AT, resolved: { state: "ok", title: "Spec note", path: "/note/n1", sharePath: "/note/n1/share" } },
    { id: "i2", source: "drive", kind: "file", ref: "f1", why: "", section: null, position: 2, addedBy: "2", addedAt: AT, resolved: { state: "refused" } },
    { id: "i3", source: "artifact", kind: "artifact", ref: "a1", why: "The launch memo", section: null, position: 3, addedBy: "1", addedAt: AT, resolved: { state: "ok", title: "Launch memo", path: "/artifact/a1" } }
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
  let projectsEmptied = false;
  const holds = new Map<string, Promise<boolean>>();
  const ownedWrites: unknown[] = [];
  let pipelinesStopped = false;
  // One pipeline and one preset of the project's own beside a shared one of each.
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
  // Every supervisor agency holds, and those standing in the room, the owner's own first.
  const everySupervisor: Supervisor[] = [
    { name: "u1", label: "Mel's helper", icon: "i-material-symbols-face-outline", owner: { kind: "person", account: "1" } },
    { name: "u7", label: "Bo's helper", icon: null, owner: { kind: "person", account: "7" } },
    { name: "team10", label: "Team helper", icon: null, owner: { kind: "unit", unit: "10", name: "Development" } }
  ];
  const inRoom: StandingSupervisor[] = [{ ...everySupervisor[0]!, removable: true }];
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
      if (path === "/sources") return Response.json(page([{ name: "note", kinds: ["note"] }, { name: "drive", kinds: ["file"] }, { name: "artifact", kinds: ["artifact"] }]));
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
          models: [{ value: "opus-x", label: "opus-x", description: "claude-code" }],
          people: [{ value: "7", label: "Bo Builder", description: "Development · Engineer" }],
          // A line longer than any picker field at any width, so a browser check sees the list cut it, not widen.
          units: [{ value: "10", label: "Development", description: "Company · Global commerce platform rebuilding programme, infrastructure and payments division" }]
        };
        const q = (url.searchParams.get("q") ?? "").toLowerCase();
        const kind = path.slice("/choices/".length);
        return Response.json(page((choices[kind] ?? []).filter((choice) => choice.label.toLowerCase().includes(q))));
      }
      if (path === "/projects" && request.method === "GET") {
        const group = url.searchParams.get("group");
        const archived = url.searchParams.get("archived") === "true";
        if (projectsEmptied || archived) return Response.json(page([]));
        if (group === "member") return Response.json(page([SHARED]));
        return Response.json(page(group !== null && group !== "own" ? [] : projects));
      }
      // The project whose room spoke last: the first, as the stand-in's room holds the only talk.
      if (path === "/projects/last-talked") {
        lastTalkedAsked += 1;
        if (lastTalkedRefused) return Response.json({ code: "forbidden", error: "Refused." }, { status: 403 });
        return Response.json({ project: FIRST, talkedAt: AT });
      }
      if (path === "/projects" && request.method === "POST") {
        // A room of its own, so a switch to it moves the room's frame.
        const made = { ...project(`p${projects.length + 1}`, String(body?.name ?? "")), room: String(100 + projects.length) };
        projects.unshift(made);
        return Response.json(made, { status: 201 });
      }
      if (found === undefined) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
      if (tail === "") {
        const held = holds.get(found.id);
        const refused = await held;
        // A hold ends with the read that takes its answer, so a release before the read arrives still reaches it.
        if (holds.get(found.id) === held) holds.delete(found.id);
        if (refused) return Response.json({ code: "forbidden", error: "Refused." }, { status: 403 });
        return Response.json(found);
      }
      const owned = /^\/(pipelines|presets)(?:\/([^/]+))?$/.exec(tail);
      if (owned !== null) {
        const [, kind, name] = owned;
        if (request.method !== "GET") ownedWrites.push({ method: request.method, path: tail, body });
        if (kind === "presets") return Response.json({ default: null, presets: [{ name: "own-preset", purpose: "Ours" }], shared: [{ name: "shared-preset", purpose: "Everyone's" }] });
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
        const state = url.searchParams.get("state");
        return Response.json(page(goals.filter((one) => state === null || one.state === state).map(answered)));
      }
      const oneGoal = /^\/goals\/([^/]+)$/.exec(tail);
      if (oneGoal !== null && request.method === "PATCH") {
        const standing = goals.find((one) => one.id === oneGoal[1]);
        if (standing === undefined) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        if (typeof body?.title === "string") standing.title = body.title;
        if (typeof body?.why === "string") standing.why = body.why;
        if ("dueAt" in (body ?? {})) standing.dueAt = typeof body?.dueAt === "number" ? body.dueAt : null;
        if (Array.isArray(body?.repositories)) standing.repositories = body.repositories.map(String);
        if (typeof body?.state === "string") {
          standing.state = body.state as Goal["state"];
          states.push({ id: standing.id, state: body.state });
        }
        return Response.json(answered(standing));
      }
      if (oneGoal !== null && request.method === "DELETE") {
        const at = goals.findIndex((one) => one.id === oneGoal[1]);
        if (at < 0) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        goals.splice(at, 1);
        // The items that named it are kept, standing under no goal as the service leaves them.
        for (const one of todos) if (one.labels?.goal === oneGoal[1]) one.labels = { ...one.labels, goal: undefined };
        for (const one of issues) if (one.goal === oneGoal[1]) one.goal = null;
        for (const one of checklist) if (one.goal === oneGoal[1]) one.goal = null;
        removed.push(oneGoal[1]);
        return Response.json(null, { status: 204 });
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
      if (tail === "/room/supervisor-choices") return Response.json(page(everySupervisor));
      if (tail === "/room/supervisors" && request.method === "POST") {
        const chosen = everySupervisor.find((one) => one.name === body?.supervisor);
        if (chosen === undefined) return Response.json({ code: "unknown-supervisor", error: "No such supervisor." }, { status: 404 });
        supervisorCalls.push({ brought: chosen.name });
        inRoom.push({ ...chosen, removable: true });
        return Response.json({ supervisors: inRoom.map((one) => one.name) });
      }
      if (tail === "/room/supervisors") return Response.json(page(inRoom));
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
    removed,
    raisedTodo,
    supervisorCalls,
    checksDone,
    pictures,
    lastTalkedAsked: () => lastTalkedAsked,
    refuseLastTalked: (on) => {
      lastTalkedRefused = on;
    },
    emptyProjects: (on) => {
      projectsEmptied = on;
    },
    holdProject: (id) => {
      const held = Promise.withResolvers<boolean>();
      holds.set(id, held.promise);
      return (refused = false) => held.resolve(refused);
    },
    ownedWrites,
    stopPipelines: (on) => {
      pipelinesStopped = on;
    },
    stop: () => void server.stop(true)
  };
}
