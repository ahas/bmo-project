// The screens' calls to the project service, each at the path the service's own API writes it (`docs/api.md`). The
// caller hands the call itself — through the console's relay in the browser, to a stand-in in a test — so this
// module names no address and no fetcher, and a screen never reaches another unit.

import type {
  Choice,
  ChoiceKind,
  Comment,
  Context,
  Found,
  Goal,
  Issue,
  Item,
  JoinedUnit,
  ListPage,
  Member,
  Opening,
  Project,
  Repository,
  Section,
  ShortGoal,
  Source,
  Todo,
  Worker
} from "../../shared/types";

export type Method = "GET" | "POST" | "PUT" | "PATCH" | "DELETE";

export type Call = <T>(path: string, options?: { method?: Method; body?: unknown; query?: Record<string, string> }) => Promise<T>;

/** A call the service answered with a refusal: its status, its code and the body it sent. */
export class Refusal extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
    readonly data: Record<string, unknown> = {}
  ) {
    super(message);
  }
}

/** A call that never reached the project service. */
export class Unreachable extends Error {}

/** What the fetcher threw, sorted into a refusal of the call itself and a call that never landed. */
export function sorted(error: unknown): Error {
  const failed = error as { response?: { status?: number }; status?: number; statusCode?: number; data?: Record<string, unknown> | null } | null;
  const status = failed?.response?.status ?? failed?.statusCode ?? failed?.status;

  if (typeof status === "number" && status > 0 && status !== 503) {
    const data = failed?.data !== null && typeof failed?.data === "object" ? failed.data : {};
    const code = typeof data.code === "string" ? data.code : "failed";
    const message = typeof data.error === "string" ? data.error : String(status);

    return new Refusal(status, code, message, data);
  }

  return new Unreachable(error instanceof Error ? error.message : String(error));
}

const seg = encodeURIComponent;

/** Every route the screens call, bound to `raw`. */
export function createProjectApi(raw: Call) {
  const call: Call = async (path, options) => {
    try {
      return await raw(path, options);
    } catch (error) {
      throw sorted(error);
    }
  };
  const at = (id: string, tail = "") => `/projects/${seg(id)}${tail}`;

  return {
    projects: (query: Record<string, string> = {}) => call<ListPage<Project>>("/projects", { query }),
    create: (body: { name: string; description?: string; unit?: string }) => call<Project>("/projects", { method: "POST", body }),
    project: (id: string) => call<Project>(at(id)),
    change: (id: string, body: { name?: string; description?: string }) => call<Project>(at(id), { method: "PATCH", body }),
    archive: (id: string) => call<Project>(at(id, "/archive"), { method: "POST" }),
    restore: (id: string) => call<Project>(at(id, "/restore"), { method: "POST" }),
    remove: (id: string) => call<null>(at(id), { method: "DELETE" }),

    open: (id: string) => call<Opening>(at(id, "/open")),
    context: (id: string) => call<Context>(at(id, "/context")),
    writeContext: (id: string, text: string, version: number) => call<Context>(at(id, "/context"), { method: "PUT", body: { text, version } }),
    goal: (id: string) => call<Goal>(at(id, "/goal")),
    writeGoal: (id: string, statement: string, conditions: string[], version: number) =>
      call<Goal>(at(id, "/goal"), { method: "PUT", body: { statement, conditions, version } }),
    reachGoal: (id: string) => call<Goal>(at(id, "/goal/reached"), { method: "POST" }),
    shortGoals: (id: string, state = "active") => call<ListPage<ShortGoal>>(at(id, "/short-goals"), { query: { state } }),
    setShortGoal: (id: string, body: { title: string; why?: string }) => call<ShortGoal>(at(id, "/short-goals"), { method: "POST", body }),
    changeShortGoal: (id: string, goal: string, body: Partial<Pick<ShortGoal, "title" | "why" | "state">>) =>
      call<ShortGoal>(at(id, `/short-goals/${seg(goal)}`), { method: "PATCH", body }),

    issues: (id: string, query: Record<string, string> = {}) => call<ListPage<Issue>>(at(id, "/issues"), { query: { limit: "200", ...query } }),
    issue: (id: string, issue: string) => call<Issue>(at(id, `/issues/${seg(issue)}`)),
    raiseIssue: (id: string, body: { title: string; body?: string; severity?: string }) => call<Issue>(at(id, "/issues"), { method: "POST", body }),
    changeIssue: (id: string, issue: string, body: Record<string, unknown>) => call<Issue>(at(id, `/issues/${seg(issue)}`), { method: "PATCH", body }),
    comment: (id: string, issue: string, body: string) => call<Comment>(at(id, `/issues/${seg(issue)}/comments`), { method: "POST", body: { body } }),

    sections: (id: string) => call<ListPage<Section>>(at(id, "/sections")),
    addSection: (id: string, name: string) => call<Section>(at(id, "/sections"), { method: "POST", body: { name } }),
    removeSection: (id: string, section: string) => call<null>(at(id, `/sections/${seg(section)}`), { method: "DELETE" }),
    link: (id: string, body: { source: string; kind: string; ref: string; why?: string; section?: string | null }) =>
      call<Item>(at(id, "/items"), { method: "POST", body }),
    unlink: (id: string, item: string) => call<null>(at(id, `/items/${seg(item)}`), { method: "DELETE" }),
    sources: () => call<ListPage<Source>>("/sources"),
    choices: (kind: ChoiceKind, q = "", role?: string) => call<ListPage<Choice>>(`/choices/${seg(kind)}`, { query: { q, ...(role ? { role } : {}) } }),
    find: (source: string, kind: string, q: string) => call<{ items: Found[] }>(`/sources/${seg(source)}/find`, { query: { kind, q } }),

    todos: (id: string) => call<ListPage<Todo>>(at(id, "/todos"), { query: { limit: "200" } }),
    raiseTodo: (id: string, body: { title: string; brief: string; role: string; model?: string; repository?: string; issue?: string }) =>
      call<Todo>(at(id, "/todos"), { method: "POST", body }),
    holdTodo: (id: string, item: string, held: boolean) =>
      call<Todo>(at(id, `/todos/${seg(item)}`), { method: "PATCH", body: held ? { held, reason: "Held from the project." } : { held } }),
    closeTodo: (id: string, item: string, reason: string) => call<Todo>(at(id, `/todos/${seg(item)}/close`), { method: "POST", body: { reason } }),

    members: (id: string) => call<ListPage<Member>>(at(id, "/members"), { query: { limit: "200" } }),
    setMember: (id: string, account: string, permission: string) =>
      call<Member>(at(id, `/members/${seg(account)}`), { method: "PUT", body: { permission } }),
    unsetMember: (id: string, account: string) => call<null>(at(id, `/members/${seg(account)}`), { method: "DELETE" }),
    units: (id: string) => call<ListPage<JoinedUnit>>(at(id, "/units")),
    joinUnit: (id: string, unit: string, permission: string) => call<JoinedUnit>(at(id, `/units/${seg(unit)}`), { method: "PUT", body: { permission } }),
    leaveUnit: (id: string, unit: string) => call<null>(at(id, `/units/${seg(unit)}`), { method: "DELETE" }),
    workers: (id: string) => call<ListPage<Worker>>(at(id, "/workers")),
    declareWorker: (id: string, body: { role: string; settings: Record<string, string> }) => call<Worker>(at(id, "/workers"), { method: "POST", body }),
    handover: (id: string, to: string) => call<Project>(at(id, "/handover"), { method: "POST", body: { to } }),
    takeOffWorker: (id: string, agent: string) => call<null>(at(id, `/workers/${seg(agent)}`), { method: "DELETE" }),
    restWorker: (id: string, agent: string, rest: boolean) => call<null>(at(id, `/workers/${seg(agent)}`), { method: "PATCH", body: { rest } }),
    repositories: (id: string) => call<ListPage<Repository>>(at(id, "/repositories")),
    include: (id: string, repository: string) => call<Repository>(at(id, `/repositories/${seg(repository)}`), { method: "PUT" }),
    leaveOut: (id: string, repository: string) => call<null>(at(id, `/repositories/${seg(repository)}`), { method: "DELETE" }),
    designate: (id: string) => call<{ supervisors: string[] }>(at(id, "/room/supervisors"), { method: "POST" })
  };
}

export type ProjectApi = ReturnType<typeof createProjectApi>;
