// The project's views, each a tab of the right panel beside its room (`docs/design.md`, 「The console surface」): the
// project's own, and one for each attached kind that asks for a tab, standing after the items.

import type { Source, SourceKind } from "../../shared/types";

export const VIEWS = ["overview", "notices", "goals", "items", "people", "settings"] as const;

export type ProjectView = (typeof VIEWS)[number];

export const VIEW_ICONS: Record<ProjectView, string> = {
  overview: "i-material-symbols-info-outline",
  notices: "i-material-symbols-notifications-outline",
  goals: "i-material-symbols-flag-outline",
  items: "i-material-symbols-link",
  people: "i-material-symbols-group-outline",
  settings: "i-material-symbols-settings-outline"
};

/** A tab of one kind: `value` is the word the address names it by. */
export interface KindTab {
  value: string;
  source: string;
  kind: SourceKind;
}

/** A tab for each kind that asks for one, named by its kind, or with its source where that word is already taken. */
export function kindTabs(sources: readonly Source[]): KindTab[] {
  const asking = sources.flatMap((source) => source.kinds.filter((kind) => kind.tab).map((kind) => ({ source: source.name, kind })));
  const taken = (word: string): boolean => (VIEWS as readonly string[]).includes(word) || asking.filter((one) => one.kind.kind === word).length > 1;
  return asking.map((one) => ({ ...one, value: taken(one.kind.kind) ? `${one.source}.${one.kind.kind}` : one.kind.kind }));
}

// Addresses kept from before the tabs were named by their kinds.
const FORMER: Record<string, string> = { artifacts: "artifact" };

/** The tab an address asks for, or none where no tab standing answers to the word. */
export function askedView(asked: string, tabs: readonly KindTab[]): string | null {
  const word = FORMER[asked] ?? asked;
  return (VIEWS as readonly string[]).includes(word) || tabs.some((tab) => tab.value === word) ? word : null;
}
