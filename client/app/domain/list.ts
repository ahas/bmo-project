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

/** One row of the list below the pinned: a project, or a section's title. */
export type ListRow =
  | { kind: "project"; key: string; project: Project }
  | { kind: "title"; key: `title-${SectionKey}`; section: SectionKey };

/** One project's marks as a reader changes them; a position left out follows the service's rule. */
export type MarkChange = Pick<ProjectMark, "project" | "pinned" | "hidden"> & Partial<Pick<ProjectMark, "position">>;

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
  const places = placesOf(input.marks);
  const hidden = new Set(input.marks.filter((mark) => mark.hidden).map((mark) => mark.project));
  const shown = (projects: readonly Project[]): Project[] => projects.filter((one) => !hidden.has(one.id));
  const unpinned = (projects: readonly Project[]): Project[] => shown(projects).filter((one) => !places.has(one.id));
  const live = [...input.own, ...input.member, ...input.unit];
  const sections: ListSection[] = [
    { key: "pinned", projects: shown(live).filter((one) => places.has(one.id)) },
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

  const byPlace = (a: Project, b: Project): number => places.get(a.id)! - places.get(b.id)!;

  return sections
    .map(({ key, projects }) => ({ key, projects: filterRecords(projects, fields, query, locale).sort(key === "pinned" ? byPlace : order(sort, locale)) }))
    .filter((section) => section.projects.length > 0);
}

/**
 * The unpinned sections as one run of rows; the pinned, hidden and archived stand outside it. The first section of
 * all takes no title here, the screen's top line naming it.
 */
export function listRows(sections: readonly ListSection[]): ListRow[] {
  return sections.flatMap((section, at): ListRow[] => {
    if (section.key === "pinned" || section.key === "hidden" || section.key === "archived") return [];
    const projects = section.projects.map((project): ListRow => ({ kind: "project", key: project.id, project }));

    return at > 0 ? [{ kind: "title", key: `title-${section.key}`, section: section.key }, ...projects] : projects;
  });
}

/**
 * What carrying the pinned project at `from` to `to` among the pinned changes: its place between its new neighbours,
 * or null where it stays where it was.
 */
export function carriedChange(pinned: readonly Project[], marks: readonly ProjectMark[], from: number, to: number): MarkChange | null {
  const carried = pinned[from];

  if (from === to || carried === undefined) return null;

  const moved = pinned.toSpliced(from, 1).toSpliced(to, 0, carried);
  const places = placesOf(marks);
  const placeAt = (at: number): number | undefined => {
    const neighbour = moved[at];

    return neighbour === undefined ? undefined : places.get(neighbour.id);
  };
  const above = placeAt(to - 1);
  const below = placeAt(to + 1);
  const change = { project: carried.id, pinned: true, hidden: false };

  if (above !== undefined && below !== undefined) return { ...change, position: (above + below) / 2 };
  if (above !== undefined) return { ...change, position: above + 1 };
  if (below !== undefined) return { ...change, position: below - 1 };

  return null;
}

/** The marks with one project's changed as the service keeps it; one that marks nothing is not held. */
export function changedMarks(marks: readonly ProjectMark[], change: MarkChange): ProjectMark[] {
  const { project, pinned, hidden } = change;
  const others = marks.filter((mark) => mark.project !== project);

  if (!pinned && !hidden) return others;

  const position = pinned ? (change.position ?? placesOf(marks).get(project) ?? lastPlace(marks)) : null;

  return [...others, { project, pinned, hidden, position }];
}

/** Where each pinned project stands, by project. */
function placesOf(marks: readonly ProjectMark[]): Map<string, number> {
  // The service gives every pinned mark a position.
  return new Map(marks.filter((mark) => mark.pinned).map((mark) => [mark.project, mark.position!]));
}

/** The place a fresh pin takes, after every pin held. */
function lastPlace(marks: readonly ProjectMark[]): number {
  const places = [...placesOf(marks).values()];

  return places.length === 0 ? 1 : Math.max(...places) + 1;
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

/** A project an address opens and the goal it names, each empty where it has none. */
export interface ProjectPlace {
  id: string;
  goal: string;
}

/** Where a project's row leads: the open project's to the address it stands at, so a press on it changes nothing, and
 *  the last open one's back to the goal chosen in it. */
export function rowAddress(project: Pick<Project, "id">, here: { id: string; fullPath: string }, left: ProjectPlace | null): string {
  if (project.id === here.id) return here.fullPath;
  const address = `/project/${encodeURIComponent(project.id)}`;
  return left?.id === project.id && left.goal !== "" ? `${address}?goal=${encodeURIComponent(left.goal)}` : address;
}

/** The goal to put back where the address lost it while the same project stayed open, else null. */
export function keptGoal(before: ProjectPlace, now: ProjectPlace): string | null {
  return now.id === before.id && now.goal === "" && before.goal !== "" ? before.goal : null;
}
