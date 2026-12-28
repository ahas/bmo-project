// The project's views, each a tab of the right panel beside its room (`docs/design.md`, 「The console surface」): the
// project's own, and one for each attached kind that asks for a tab, standing after the items.

import type { Source, SourceKind } from "../../shared/types";

export const VIEWS = ["overview", "notices", "todos", "items"] as const;

export type ProjectView = (typeof VIEWS)[number];

export const VIEW_ICONS: Record<ProjectView, string> = {
  overview: "i-material-symbols-info-outline",
  notices: "i-material-symbols-notifications-outline",
  todos: "i-material-symbols-checklist",
  items: "i-material-symbols-link"
};

/** A tab of one kind: `value` is the word the address names it by. */
export interface KindTab {
  value: string;
  source: string;
  kind: SourceKind;
}

// Words no kind's tab takes: the views, and the words older addresses name a place of the project by.
const RESERVED: readonly string[] = [...VIEWS, "goals", "people", "settings"];

/** A tab for each kind that asks for one, named by its kind, or with its source where that word is already taken. */
export function kindTabs(sources: readonly Source[]): KindTab[] {
  const asking = sources.flatMap((source) => source.kinds.filter((kind) => kind.tab).map((kind) => ({ source: source.name, kind })));
  const taken = (word: string): boolean => RESERVED.includes(word) || asking.filter((one) => one.kind.kind === word).length > 1;
  return asking.map((one) => ({ ...one, value: taken(one.kind.kind) ? `${one.source}.${one.kind.kind}` : one.kind.kind }));
}

// Addresses kept from before the tabs were named by their kinds.
const FORMER: Record<string, string> = { artifacts: "artifact", goals: "todos" };

/** The tab an address asks for, or none where no tab standing answers to the word. */
export function askedView(asked: string, tabs: readonly KindTab[], views: readonly string[] = VIEWS): string | null {
  const word = FORMER[asked] ?? asked;
  return views.includes(word) || tabs.some((tab) => tab.value === word) ? word : null;
}

/** What an address that names a goal or a TODO item asks for: the TODO tab, and the goal to show under it. None where
 *  it names neither. The goal is none for the words former addresses used for no single goal. */
export function askedArrival(query: { goal?: unknown; todo?: unknown }): { goal: string | null } | null {
  if (typeof query.goal !== "string" && typeof query.todo !== "string") return null;
  const goal = typeof query.goal === "string" && !["", "none", "all"].includes(query.goal) ? query.goal : null;
  return { goal };
}
