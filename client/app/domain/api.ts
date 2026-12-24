// The screens' calls to the project service, each at the path the service's own API writes it (`docs/api.md`). The
// caller hands the call itself — through the console's relay in the browser, to a stand-in in a test — so this
// module names no address and no fetcher, and a screen never reaches another unit.

import type {
  ChecklistEntry,
  Choice,
  ChoiceKind,
  Comment,
  Context,
  Found,
  Goal,
  Issue,
  Item,
  JoinedUnit,
  LinkedRoom,
  ListPage,
  Member,
  Notices,
  Opening,
  OwnedPipelines,
  OwnSupervisor,
  OwnSupervisorChoices,
  OwnSupervisorFields,
  Project,
  ProjectMark,
  Repository,
  Section,
  Source,
  StandingSupervisor,
  Supervisor,
  SupervisorModels,
  SupervisorSettings,
  SupervisorSettingsChange,
  Tag,
  Todo,
  Worker
} from "../../shared/types";

export type Method = "GET" | "POST" | "PUT" | "PATCH" | "DELETE";

export type Call = <T>(path: string, options?: { method?: Method; body?: unknown; query?: Record<string, string> }) => Promise<T>;

/** A call the service answered with a refusal: its status, its code and its words. */
export class Refusal extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string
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

    return new Refusal(status, code, message);
  }

  return new Unreachable(error instanceof Error ? error.message : String(error));
}

/** What a tag is made of, as its form writes it. */
export type TagFields = Pick<Tag, "name" | "description" | "color">;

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

  const settingsOf = (id: string, supervisor: string): string => at(id, `/room/supervisors/${seg(supervisor)}/settings`);

  return {
    projects: (query: Record<string, string> = {}) => call<ListPage<Project>>("/projects", { query }),
    create: (body: { name: string; description?: string; unit?: string }) => call<Project>("/projects", { method: "POST", body }),
    project: (id: string) => call<Project>(at(id)),
    lastTalked: () => call<{ project: Project | null; talkedAt: number | null }>("/projects/last-talked"),
    marks: () => call<ListPage<ProjectMark>>("/projects/marks"),
    setMarks: (id: string, marks: Pick<ProjectMark, "pinned" | "hidden">) => call<ProjectMark>(at(id, "/marks"), { method: "PUT", body: marks }),
    notices: (id: string) => call<Notices>(at(id, "/notices")),
    checkDone: (id: string, item: string) => call<null>(at(id, `/notices/checks/${seg(item)}`), { method: "DELETE" }),
    change: (id: string, body: { name?: string; description?: string }) => call<Project>(at(id), { method: "PATCH", body }),
    setPicture: (id: string, file: File) => call<Project>(at(id, "/picture"), { method: "PUT", body: file }),
    dropPicture: (id: string) => call<Project>(at(id, "/picture"), { method: "DELETE" }),
    archive: (id: string) => call<Project>(at(id, "/archive"), { method: "POST" }),
    restore: (id: string) => call<Project>(at(id, "/restore"), { method: "POST" }),
    remove: (id: string) => call<null>(at(id), { method: "DELETE" }),

    open: (id: string) => call<Opening>(at(id, "/open")),
    context: (id: string) => call<Context>(at(id, "/context")),
    writeContext: (id: string, text: string, version: number) => call<Context>(at(id, "/context"), { method: "PUT", body: { text, version } }),
    goals: (id: string) => call<ListPage<Goal>>(at(id, "/goals")),
    setGoal: (id: string, body: { title: string; why?: string; dueAt?: number; repositories?: string[] }) =>
      call<Goal>(at(id, "/goals"), { method: "POST", body }),
    changeGoal: (id: string, goal: string, body: Record<string, unknown>) =>
      call<Goal>(at(id, `/goals/${seg(goal)}`), { method: "PATCH", body }),
    removeGoal: (id: string, goal: string) => call<null>(at(id, `/goals/${seg(goal)}`), { method: "DELETE" }),

    issues: (id: string) => call<ListPage<Issue>>(at(id, "/issues"), { query: { limit: "200" } }),
    issue: (id: string, issue: string) => call<Issue>(at(id, `/issues/${seg(issue)}`)),
    raiseIssue: (id: string, body: { title: string; body?: string; severity?: string; goal?: string }) => call<Issue>(at(id, "/issues"), { method: "POST", body }),
    changeIssue: (id: string, issue: string, body: Record<string, unknown>) => call<Issue>(at(id, `/issues/${seg(issue)}`), { method: "PATCH", body }),
    comment: (id: string, issue: string, body: string) => call<Comment>(at(id, `/issues/${seg(issue)}/comments`), { method: "POST", body: { body } }),

    tags: (id: string) => call<ListPage<Tag>>(at(id, "/tags")),
    addTag: (id: string, body: TagFields) => call<Tag>(at(id, "/tags"), { method: "POST", body }),
    changeTag: (id: string, tag: string, body: TagFields) => call<Tag>(at(id, `/tags/${seg(tag)}`), { method: "PATCH", body }),
    removeTag: (id: string, tag: string) => call<null>(at(id, `/tags/${seg(tag)}`), { method: "DELETE" }),

    addSection: (id: string, name: string) => call<Section>(at(id, "/sections"), { method: "POST", body: { name } }),
    removeSection: (id: string, section: string) => call<null>(at(id, `/sections/${seg(section)}`), { method: "DELETE" }),
    link: (id: string, body: { source: string; kind: string; ref: string; why?: string; section?: string | null }) =>
      call<Item>(at(id, "/items"), { method: "POST", body }),
    unlink: (id: string, item: string) => call<null>(at(id, `/items/${seg(item)}`), { method: "DELETE" }),
    sources: () => call<ListPage<Source>>("/sources"),
    choices: (kind: ChoiceKind, q = "", role?: string) => call<ListPage<Choice>>(`/choices/${seg(kind)}`, { query: { q, ...(role ? { role } : {}) } }),
    find: (source: string, kind: string, q: string) => call<{ items: Found[] }>(`/sources/${seg(source)}/find`, { query: { kind, q } }),

    todos: (id: string, query: Record<string, string> = {}) => call<ListPage<Todo>>(at(id, "/todos"), { query: { limit: "200", ...query } }),
    raiseTodo: (
      id: string,
      body: { title: string; goalText: string; background?: string; role: string; model?: string; repository?: string; goal?: string; issue?: string; pipeline?: string }
    ) => call<Todo>(at(id, "/todos"), { method: "POST", body }),

    pipelines: (id: string) => call<OwnedPipelines>(at(id, "/pipelines")),
    choosePipeline: (id: string, name: string | null) => call<OwnedPipelines>(at(id, "/pipelines"), { method: "PATCH", body: { default: name } }),
    pipeline: (id: string, name: string, version: number | null) =>
      call<unknown>(at(id, `/pipelines/${seg(name)}`), version === null ? {} : { query: { version: String(version) } }),
    makePipeline: (id: string, body: object) => call<unknown>(at(id, "/pipelines"), { method: "POST", body }),
    changePipeline: (id: string, name: string, body: object) => call<unknown>(at(id, `/pipelines/${seg(name)}`), { method: "PUT", body }),
    removePipeline: (id: string, name: string) => call<null>(at(id, `/pipelines/${seg(name)}`), { method: "DELETE" }),
    pipelineChoices: (id: string) => call<unknown>(at(id, "/pipeline-choices")),
    checklist: (id: string) => call<ListPage<ChecklistEntry>>(at(id, "/checklist")),
    addCheck: (id: string, body: { text: string; goal?: string }) => call<ChecklistEntry>(at(id, "/checklist"), { method: "POST", body }),
    changeCheck: (id: string, entry: string, body: { done?: boolean; position?: number }) =>
      call<ChecklistEntry>(at(id, `/checklist/${seg(entry)}`), { method: "PATCH", body }),
    removeCheck: (id: string, entry: string) => call<null>(at(id, `/checklist/${seg(entry)}`), { method: "DELETE" }),

    members: (id: string) => call<ListPage<Member>>(at(id, "/members"), { query: { limit: "200" } }),
    setMember: (id: string, account: string, permission: string) =>
      call<Member>(at(id, `/members/${seg(account)}`), { method: "PUT", body: { permission } }),
    units: (id: string) => call<ListPage<JoinedUnit>>(at(id, "/units")),
    joinUnit: (id: string, unit: string, permission: string) => call<JoinedUnit>(at(id, `/units/${seg(unit)}`), { method: "PUT", body: { permission } }),
    leaveUnit: (id: string, unit: string) => call<null>(at(id, `/units/${seg(unit)}`), { method: "DELETE" }),
    workers: (id: string) => call<ListPage<Worker>>(at(id, "/workers")),
    declareWorker: (id: string, body: { role: string; settings: Record<string, string> }) => call<Worker>(at(id, "/workers"), { method: "POST", body }),
    handover: (id: string, to: string) => call<Project>(at(id, "/handover"), { method: "POST", body: { to } }),
    takeOffWorker: (id: string, agent: string) => call<null>(at(id, `/workers/${seg(agent)}`), { method: "DELETE" }),
    restWorker: (id: string, agent: string, rest: boolean) => call<null>(at(id, `/workers/${seg(agent)}`), { method: "PATCH", body: { rest } }),
    followWorker: (id: string, agent: string, follow: string[]) => call<null>(at(id, `/workers/${seg(agent)}`), { method: "PATCH", body: { follow } }),
    repositories: (id: string) => call<ListPage<Repository>>(at(id, "/repositories")),
    include: (id: string, repository: string) => call<Repository>(at(id, `/repositories/${seg(repository)}`), { method: "PUT" }),
    leaveOut: (id: string, repository: string) => call<null>(at(id, `/repositories/${seg(repository)}`), { method: "DELETE" }),
    supervisors: (id: string) => call<ListPage<StandingSupervisor>>(at(id, "/room/supervisors")),
    linkedRooms: (id: string) => call<ListPage<LinkedRoom>>(at(id, "/linked-rooms")),
    linkRoom: (id: string, room: string) => call<null>(at(id, `/linked-rooms/${seg(room)}`), { method: "PUT" }),
    unlinkRoom: (id: string, room: string) => call<null>(at(id, `/linked-rooms/${seg(room)}`), { method: "DELETE" }),
    supervisorChoices: (id: string) => call<ListPage<Supervisor>>(at(id, "/room/supervisor-choices")),
    bringSupervisor: (id: string, supervisor: string) =>
      call<{ supervisors: string[] }>(at(id, "/room/supervisors"), { method: "POST", body: { supervisor } }),
    takeOutSupervisor: (id: string, supervisor: string) =>
      call<{ supervisors: string[] }>(at(id, `/room/supervisors/${seg(supervisor)}`), { method: "DELETE" }),
    ownSupervisorChoices: (id: string) => call<OwnSupervisorChoices>(at(id, "/own-supervisors/choices")),
    ownSupervisor: (id: string, name: string) => call<OwnSupervisor>(at(id, `/own-supervisors/${seg(name)}`)),
    makeOwnSupervisor: (id: string, body: OwnSupervisorFields) =>
      call<{ supervisor: OwnSupervisor }>(at(id, "/own-supervisors"), { method: "POST", body }),
    changeOwnSupervisor: (id: string, name: string, body: OwnSupervisorFields) =>
      call<OwnSupervisor>(at(id, `/own-supervisors/${seg(name)}`), { method: "PATCH", body }),
    removeOwnSupervisor: (id: string, name: string) => call<null>(at(id, `/own-supervisors/${seg(name)}`), { method: "DELETE" }),
    supervisorSettings: (id: string, supervisor: string) => call<SupervisorSettings>(settingsOf(id, supervisor)),
    supervisorModels: (id: string, supervisor: string) => call<SupervisorModels>(`${settingsOf(id, supervisor)}/models`),
    changeSupervisorSettings: (id: string, supervisor: string, body: SupervisorSettingsChange) =>
      call<SupervisorSettings>(settingsOf(id, supervisor), { method: "PATCH", body }),
    forgetSupervisorSettings: (id: string, supervisor: string) => call<null>(settingsOf(id, supervisor), { method: "DELETE" })
  };
}
