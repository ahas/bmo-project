import type { Issue, Item, Project, Section, Worker } from "../../shared/types";

// A stand-in of the project service for the browser tests: the reads the screens make and the writes they press,
// held in memory, so a test drives the screens without the service and the units it calls. The reader owns one
// project with a section, a resolved item and one it may not open, and one agent declared for it. Of its two
// sources the note answers its find and the drive refuses the reader, as a source that will not search for them
// does. Every path it does not know answers 404.

const AT = Date.UTC(2030, 4, 1);

function project(id: string, name: string): Project {
  return {
    id,
    name,
    description: "Ship the shop.",
    icon: "",
    owner: { kind: "person", account: "1" },
    access: "owner",
    room: "77",
    queue: `project-${id}`,
    standing: { room: "ready", queue: "ready", members: "ready" },
    createdAt: AT,
    changedAt: AT,
    archivedAt: null
  };
}

export const FIRST = project("p1", "Shop launch");

/** Starts the stand-in on a free loopback port; `stop` takes it down. */
export function standIn(): { address: string; linked: unknown[]; rested: unknown[]; stop: () => void } {
  const projects: Project[] = [FIRST];
  const sections: Section[] = [{ id: "s1", name: "Research", position: 1 }];
  const linked: unknown[] = [];
  /** Every rest the screens wrote, each call's body. */
  const rested: unknown[] = [];
  const items: Item[] = [
    { id: "i1", source: "note", kind: "note", ref: "n1", why: "The spec", section: "s1", position: 1, addedBy: "1", addedAt: AT, resolved: { state: "ok", title: "Spec note", path: "/note/n1", sharePath: "/note/n1/share" } },
    { id: "i2", source: "drive", kind: "file", ref: "f1", why: "", section: null, position: 2, addedBy: "2", addedAt: AT, resolved: { state: "refused" } }
  ];
  const issues: Issue[] = [];
  // The owner's own agent, declared for the project and at rest, so the people view's agent row is driven and
  // its own rest switch is read there and pressed.
  const workers: Worker[] = [{ agent: "a1", role: "coder", account: "1", label: "Shop hand", rest: true }];
  const page = <T>(list: T[]) => ({ items: list, more: false });

  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(request) {
      const url = new URL(request.url);
      const path = url.pathname;
      const body = request.method === "GET" ? null : ((await request.json().catch(() => null)) as Record<string, unknown> | null);
      const one = /^\/projects\/([^/]+)(\/.*)?$/.exec(path);
      const found = one ? projects.find((standing) => standing.id === one[1]) : undefined;
      const tail = one?.[2] ?? "";

      if (path === "/events") return new Response(new ReadableStream({ start() {} }), { headers: { "content-type": "text/event-stream" } });
      if (path === "/sources") return Response.json(page([{ name: "note", kinds: ["note"] }, { name: "drive", kinds: ["file"] }]));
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
          roles: [{ value: "coder", label: "Coder", description: "Writes code" }],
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
        return Response.json(page(archived || (group !== null && group !== "own") ? [] : projects));
      }
      if (path === "/projects" && request.method === "POST") {
        const made = project(`p${projects.length + 1}`, String(body?.name ?? ""));
        projects.unshift(made);
        return Response.json(made, { status: 201 });
      }
      if (found === undefined) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
      if (tail === "") return Response.json(found);
      if (tail === "/context") return Response.json({ text: "We build a shop.", version: 1, writtenBy: "1", writtenAt: AT });
      if (tail === "/goal") return Response.json({ statement: "", conditions: [], reachedAt: null, version: 0, writtenBy: null, writtenAt: null });
      if (tail === "/short-goals") return Response.json(page([]));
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
          goal: null,
          items: [],
          todos: []
        };
        issues.unshift(raised);
        return Response.json(raised, { status: 201 });
      }
      if (tail === "/issues") return Response.json(page(issues));
      if (tail === "/todos") return Response.json(page([]));
      if (tail === "/members") return Response.json(page([{ account: "1", permission: "owner", own: "owner", via: [] }]));
      if (tail === "/workers") return Response.json(page(workers));
      const resting = /^\/workers\/([^/]+)$/.exec(tail);

      if (resting !== null && request.method === "PATCH") {
        const worker = workers.find((one) => one.agent === resting[1]);

        if (worker === undefined) return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
        rested.push(body);
        worker.rest = body?.rest === true;

        return Response.json(null);
      }

      if (["/units", "/repositories"].includes(tail)) return Response.json(page([]));

      return Response.json({ code: "not-found", error: "Not found." }, { status: 404 });
    }
  });

  return { address: `http://127.0.0.1:${server.port}`, linked, rested, stop: () => void server.stop(true) };
}
