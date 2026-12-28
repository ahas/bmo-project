// The shapes the project service answers (`docs/api.md`), as the screens read them.

export type Permission = "read" | "edit" | "manage" | "owner";

export interface ListPage<T> {
  items: T[];
  more: boolean;
}

/** The colours a project's face stands in, the names of the console's face tones. */
export type ProjectColor = "red" | "orange" | "amber" | "emerald" | "teal" | "sky" | "violet" | "pink";

export interface Project {
  id: string;
  name: string;
  description: string;
  icon: string;
  /** When the picture was last put; none means the project has no picture. */
  pictureAt: number | null;
  color: ProjectColor;
  owner: { kind: "person"; account: string } | { kind: "unit"; unit: string };
  access: Permission;
  room: string | null;
  queue: string;
  /** Which of the services a project keeps things in are installed. */
  offers: { pipelines: boolean };
  standing: { room: "ready" | "pending"; queue: "ready" | "pending"; members: "ready" | "pending" };
  createdAt: number;
  changedAt: number;
  archivedAt: number | null;
}

/** What the reader marked on a project for themselves. */
export interface ProjectMark {
  project: string;
  pinned: boolean;
  hidden: boolean;
  /** Where the pinned group holds it, smaller standing higher; null where it is not pinned. */
  position: number | null;
}

/** The default a project chose, and whether it is one of the shared ones; none where the shared default holds. */
export interface OwnedDefault {
  name: string;
  shared: boolean;
}

/** The pipelines a project's jobs can run (`docs/api.md`, 「Pipelines」). */
export interface OwnedPipelines {
  default: OwnedDefault | null;
  pipelines: { name: string; version: number }[];
  shared: { name: string; version: number }[];
}

export interface Context {
  text: string;
  version: number;
  writtenBy: string | null;
  writtenAt: number | null;
}

export interface Goal {
  id: string;
  title: string;
  why: string;
  dueAt: number | null;
  state: GoalState;
  position: number;
  setBy: string;
  setAt: number;
  /** The project's repositories the goal concerns; none means all of them. */
  repositories: string[];
  issues: string[];
  todos: TodoRef[];
  progress: GoalProgress;
}

export type GoalState = "planned" | "active" | "done";

/** A goal's items read off bmo-job: how many are done, over how many stand. */
export interface GoalProgress {
  done: number;
  total: number;
}

export interface Todo {
  id: string;
  title: string;
  state: string;
  labels?: Record<string, string>;
}

/** A line of the project's checklist (`docs/api.md`, 「Checklist」). */
export interface ChecklistEntry {
  id: string;
  text: string;
  done: boolean;
  goal: string | null;
  position: number;
  madeBy: string;
  madeAt: number;
  changedAt: number;
}

export interface TodoRef {
  itemId: string;
  title: string;
  state: string;
  /** The ids of the tags on it, as a goal's entry answers them; an issue's raised item carries none. */
  tags?: string[];
}

export type IssueState = "open" | "in-progress" | "resolved" | "closed";
export type Severity = "low" | "normal" | "high" | "critical";

export interface Comment {
  id: string;
  body: string;
  by: string;
  at: number;
}

export interface Issue {
  id: string;
  number: number;
  title: string;
  body: string;
  state: IssueState;
  severity: Severity;
  labels: string[];
  raisedBy: string;
  raisedAt: number;
  assignee: string | null;
  goal: string | null;
  items: string[];
  /** The ids of the tags on it. */
  tags: string[];
  todos: TodoRef[];
  comments?: Comment[];
}

/** A tag of the project, put on an entry of the goals view (`docs/api.md`, 「Tags」). */
export interface Tag {
  id: string;
  name: string;
  /** What the tag is put on, in the project's own words. */
  description: string;
  color: ProjectColor;
  position: number;
}

export interface Section {
  id: string;
  name: string;
  position: number;
}

export interface Resolved {
  state: "ok" | "gone" | "refused" | "unreachable" | "absent";
  title?: string;
  icon?: string;
  summary?: string;
  path?: string;
  sharePath?: string;
}

export interface Item {
  id: string;
  source: string;
  kind: string;
  ref: string;
  why: string;
  section: string | null;
  position: number;
  addedBy: string;
  addedAt: number;
  resolved?: Resolved;
}

/** A question one of the project's jobs put to a person and still waits on (`docs/api.md`, 「Notices」). */
export interface NoticeQuestion {
  id: string;
  itemId: string;
  title: string;
  text: string;
  choices: unknown;
  recommendation: unknown;
  state: string;
  dueAt: number | null;
}

/** A check a supervisor left on one of the project's items whose work is done. */
export interface NoticeCheck {
  itemId: string;
  title: string;
  check: string;
}

/** What waits on the project's people. */
export interface Notices {
  questions: NoticeQuestion[];
  checks: NoticeCheck[];
}

export interface Opening {
  sections: Section[];
  items: Item[];
}

export interface Member {
  account: string;
  permission: Permission;
  own: string | null;
  via: string[];
}

export interface JoinedUnit {
  unit: string;
  name: string;
  permission: "read" | "edit" | "manage";
}

export interface Worker {
  agent: string;
  role: string;
  account: string;
  /** The global seat this one is a copy of, or none where its member declared it. */
  copiedFrom?: string | null;
  /** The name agency shows the agent by, its key where it answers none. */
  label?: string;
  /** Whether its seat rests: it asks for this project's work of its own no further, and a job named for it still
   * goes out on it. This project's own switch, another thing than taking the worker off. */
  rest: boolean;
  /** The global seat's settings this copy holds a value of its own for; the rest follow the seat. */
  overrides: string[];
  /** Whether it is the reader's own. */
  mine: boolean;
}

/** Whose a supervisor is, as agency files it (`docs/api.md`, 「What stands up with a project」). */
export type SupervisorOwner = { kind: "person"; account: string } | { kind: "unit"; unit: string; name: string };

/** A supervisor: its name, the label it is shown by, its icon and whose it is. */
export interface Supervisor {
  name: string;
  label: string;
  icon: string | null;
  owner: SupervisorOwner | null;
}

/** A room linked to the project's room, where the project's session answers too. */
export interface LinkedRoom {
  id: string;
  title: string | null;
}

/** A supervisor standing in the project's room, and whether the reader may take it out. */
export interface StandingSupervisor extends Supervisor {
  removable: boolean;
  /** The names of what the project sets apart from the supervisor's own settings in its room. */
  apart: string[];
  /** Whether it is the project's alone, which is deleted rather than taken out. */
  own: boolean;
  /** Whether it rests, the project archived or its maker out of it. */
  resting: boolean;
}

export interface ModelChoice {
  provider: string;
  model: string;
}

/** What a room does with one skill or MCP server, null where it follows the supervisor. */
export type ExtensionChange = "added" | "removed" | null;

export interface SettingExtension {
  name: string;
  builtIn: boolean;
  /** Whether the supervisor is handed it. */
  supervisor: boolean;
  change: ExtensionChange;
}

/** A room's settings of one supervisor, each with the supervisor's value beside the one in use (agency's
 * `docs/api.md`, 「own-room-settings」). */
export interface SupervisorSettings {
  instructions: string | null;
  model: { supervisor: ModelChoice | null; value: ModelChoice | null };
  effort: { supervisor: string | null; value: string | null };
  origins: Record<"instructions" | "model" | "effort" | "skills" | "mcp", "supervisor" | "own">;
  skills: SettingExtension[];
  mcp: SettingExtension[];
  /** Whether the reader may add what the supervisor is not handed. */
  mayAdd: boolean;
}

export interface SupervisorModels {
  providers: { provider: string; models: { id: string; efforts: (string | null)[] }[]; unread: string | null }[];
}

export interface ExtensionItem {
  name: string;
  builtIn: boolean;
}

/** The fields a change names; null gives one back to the supervisor. */
export interface SupervisorSettingsChange {
  instructions?: string | null;
  provider?: string | null;
  model?: string | null;
  effort?: string | null;
  skills?: { added: ExtensionItem[]; removed: ExtensionItem[] } | null;
  mcp?: { added: ExtensionItem[]; removed: ExtensionItem[] } | null;
}

/** A supervisor of the project's own, as agency keeps it. */
export interface OwnSupervisor {
  name: string;
  label: string;
  icon: string | null;
  persona: string | null;
  provider: string | null;
  model: string | null;
  effort: string | null;
  /** The capabilities it is limited to, or null for no limit. */
  toolsAllowed: string[] | null;
  skills: ExtensionItem[];
  mcp: ExtensionItem[];
  liveOn: boolean;
  /** Whether the reader may add what it is not handed. */
  mayAdd: boolean;
}

/** What the reader may choose for one. */
export interface OwnSupervisorChoices {
  providers: { provider: string; models: { id: string; efforts: (string | null)[]; inService: boolean }[]; unread?: string | null }[];
  skills: ExtensionItem[];
  mcp: ExtensionItem[];
  /** The capabilities a tool limit may name. */
  capabilities: string[];
  /** Those a supervisor with no limit holds. */
  unlimited: string[];
}

/** The fields making or changing one names. */
export interface OwnSupervisorFields {
  label?: string;
  icon?: string;
  persona?: string | null;
  provider?: string;
  model?: string;
  effort?: string | null;
  toolsAllowed?: string[] | null;
  skills?: ExtensionItem[];
  mcp?: ExtensionItem[];
  liveOn?: boolean;
}

export interface Repository {
  repository: string;
  addedBy: string;
  addedAt: number;
}

/** The kinds a screen chooses among (`docs/api.md`, 「Choices」). */
export type ChoiceKind = "people" | "units" | "roles" | "models" | "repositories" | "agents" | "rooms";

/** One choice: the word handed on, what a person reads, and a line under it. */
export interface Choice {
  value: string;
  label: string;
  description: string | null;
}

/** A name by language code, as an attached service announces it. */
export type Names = Record<string, string>;

export interface SourceKind {
  kind: string;
  name: Names;
  icon: string;
  /** Whether the kind's things stand in a tab of their own. */
  tab: boolean;
}

/** An attached service a project links from; `name` is what its items carry as `source`. */
export interface Source {
  name: string;
  label: Names;
  icon: string;
  kinds: SourceKind[];
}

export interface Found {
  ref: string;
  title: string;
  summary?: string;
}
