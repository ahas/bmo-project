// How the project list is laid out for its reader and what a row's menu offers, apart from any screen.

import { filterRecords } from "bmo-ui/shared/search";

import { reaches } from "./access";

import type { Project, ProjectMark } from "../../shared/types";

export const LIST_SORTS = ["changed", "created", "name"] as const;

export type ListSort = (typeof LIST_SORTS)[number];

export type SectionKey = "pinned" | "own" | "member" | "unit" | "hidden" | "archived";

export interface ListSection {
  key: SectionKey;
  projects: Project[];
}

export interface ListInput {
  own: readonly Project[];
  member: readonly Project[];
  unit: readonly Project[];
  archived: readonly Project[];
  marks: readonly ProjectMark[];
  sort: ListSort;
  query: string;
  showHidden: boolean;
  locale: string;
}

/** The sections the list draws, in their order, each project in exactly one and no section empty. */
export function listSections(input: ListInput): ListSection[] {
  const { sort, query, locale } = input;
  const pinned = new Set(input.marks.filter((mark) => mark.pinned).map((mark) => mark.project));
  const hidden = new Set(input.marks.filter((mark) => mark.hidden).map((mark) => mark.project));
  const shown = (projects: readonly Project[]): Project[] => projects.filter((one) => !hidden.has(one.id));
  const unpinned = (projects: readonly Project[]): Project[] => shown(projects).filter((one) => !pinned.has(one.id));
  const live = [...input.own, ...input.member, ...input.unit];
  const sections: ListSection[] = [
    { key: "pinned", projects: shown(live).filter((one) => pinned.has(one.id)) },
    { key: "own", projects: unpinned(input.own) },
    { key: "member", projects: unpinned(input.member) },
    { key: "unit", projects: unpinned(input.unit) },
    { key: "hidden", projects: input.showHidden ? [...live, ...input.archived].filter((one) => hidden.has(one.id)) : [] },
    { key: "archived", projects: shown(input.archived) }
  ];
  const fields = (one: Project) => [
    { label: "name", text: one.name, shown: true },
    { label: "description", text: one.description, shown: true }
  ];

  return sections
    .map(({ key, projects }) => ({ key, projects: filterRecords(projects, fields, query, locale).sort(order(sort, locale)) }))
    .filter((section) => section.projects.length > 0);
}

/** The project the bare address opens: the one named, else the first shown once the list is read. */
export async function openingPick(named: Project | null, listRead: Promise<void>, sections: () => readonly ListSection[]): Promise<string | null> {
  if (named !== null) return named.id;
  await listRead;
  return sections().find((section) => section.key !== "hidden")?.projects[0]?.id ?? null;
}

function order(sort: ListSort, locale: string): (a: Project, b: Project) => number {
  if (sort === "name") return (a, b) => a.name.localeCompare(b.name, locale);
  const moment = sort === "created" ? "createdAt" : "changedAt";
  return (a, b) => b[moment] - a[moment];
}

const SORT_KEY = "bmo-project-sort";

/** The sort kept in this browser, the newest changed first where none is kept or storage is refused. */
export function readSort(): ListSort {
  try {
    const kept = localStorage.getItem(SORT_KEY);
    return LIST_SORTS.find((sort) => sort === kept) ?? "changed";
  } catch {
    return "changed";
  }
}

/** Keeps the sort for the next visit; a browser that refuses keeps it for this page alone. */
export function keepSort(sort: ListSort): void {
  try {
    localStorage.setItem(SORT_KEY, sort);
  } catch {
    // Storage refused: the choice holds while the page stands.
  }
}

export type MenuAct = "pin" | "unpin" | "rename" | "hide" | "unhide" | "archive" | "restore" | "delete";

/** What a row's menu offers its reader, in the groups the menu parts, `delete` alone in the last. */
export function menuActs(project: Project, mark: Pick<ProjectMark, "pinned" | "hidden"> | undefined): MenuAct[][] {
  const archived = project.archivedAt !== null;
  const hidden = mark?.hidden === true;
  const manages = reaches(project.access, "manage");
  const own: MenuAct[] = [];
  if (!archived && !hidden) own.push(mark?.pinned ? "unpin" : "pin");
  if (!archived && manages) own.push("rename");
  own.push(hidden ? "unhide" : "hide");
  const keeping: MenuAct[] = manages ? [archived ? "restore" : "archive"] : [];
  const ending: MenuAct[] = project.access === "owner" ? ["delete"] : [];

  return [own, keeping, ending].filter((group) => group.length > 0);
}
