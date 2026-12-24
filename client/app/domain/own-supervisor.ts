// What the form of a project's own supervisor holds, and what it sends to make or change one (`docs/api.md`, 「A
// project's own supervisors」).

import type { ExtensionItem, ModelChoice, OwnSupervisor, OwnSupervisorChoices, OwnSupervisorFields } from "../../shared/types";

/** The face a new one wears until another is chosen. */
export const DEFAULT_ICON = "i-material-symbols-face-outline";

export interface OwnSupervisorForm {
  label: string;
  icon: string;
  persona: string;
  model: ModelChoice | null;
  effort: string | null;
  /** The capabilities it holds, or null for no limit of its own. */
  tools: string[] | null;
  skills: ExtensionItem[];
  mcp: ExtensionItem[];
  liveOn: boolean;
}

export const itemKey = (item: ExtensionItem): string => `${item.builtIn}:${item.name}`;

const builtIns = (items: ExtensionItem[]): ExtensionItem[] => items.filter((item) => item.builtIn).map(({ name, builtIn }) => ({ name, builtIn }));

/** The form a new one opens with: every built-in, nothing attached and no tool limit. */
export function blankForm(choices: OwnSupervisorChoices): OwnSupervisorForm {
  return { label: "", icon: DEFAULT_ICON, persona: "", model: null, effort: null, tools: null, skills: builtIns(choices.skills), mcp: builtIns(choices.mcp), liveOn: false };
}

export function formOfOwn(read: OwnSupervisor): OwnSupervisorForm {
  return {
    label: read.label,
    icon: read.icon ?? DEFAULT_ICON,
    persona: read.persona ?? "",
    model: read.provider !== null && read.model !== null ? { provider: read.provider, model: read.model } : null,
    effort: read.effort,
    tools: read.toolsAllowed,
    skills: read.skills,
    mcp: read.mcp,
    liveOn: read.liveOn
  };
}

const same = (one: string[], other: string[]): boolean => one.length === other.length && one.every((held) => other.includes(held));

/** The capabilities the form holds on: without a limit, those no limit leaves it. */
export const toolsOn = (tools: string[] | null, unlimited: string[]): string[] => tools ?? unlimited;

/** The limit once `capability` is switched, back to none where what is on is what no limit gives. */
export function switchedTools(tools: string[] | null, unlimited: string[], capability: string, on: boolean): string[] | null {
  const rest = toolsOn(tools, unlimited).filter((held) => held !== capability);
  const next = on ? [...rest, capability] : rest;

  return same(next, unlimited) ? null : next;
}

/** The items once `item` is switched. */
export function switchedItems(items: ExtensionItem[], item: ExtensionItem, on: boolean): ExtensionItem[] {
  const rest = items.filter((held) => itemKey(held) !== itemKey(item));

  return on ? [...rest, { name: item.name, builtIn: item.builtIn }] : rest;
}

/** What the switches of one kind list: what it holds as read and what may be chosen. One who may not add is not
 *  offered the items of their own account. */
export function listedItems(offered: ExtensionItem[], held: ExtensionItem[], mayAdd: boolean): ExtensionItem[] {
  const listed = new Map(held.map((item) => [itemKey(item), item]));
  for (const item of offered) if (mayAdd || item.builtIn) listed.set(itemKey(item), item);

  return [...listed.values()].sort((a, b) => Number(b.builtIn) - Number(a.builtIn) || a.name.localeCompare(b.name));
}

const sameItems = (one: ExtensionItem[], other: ExtensionItem[]): boolean => same(one.map(itemKey), other.map(itemKey));
const sameTools = (one: string[] | null, other: string[] | null): boolean => (one === null || other === null ? one === other : same(one, other));

/** The fields `form` changes from what was opened, and no other. A model goes with its provider and its effort. */
export function changedFields(opened: OwnSupervisorForm, form: OwnSupervisorForm): OwnSupervisorFields {
  const change: OwnSupervisorFields = {};
  const label = form.label.trim();
  const persona = form.persona.trim();

  if (label !== opened.label.trim()) change.label = label;
  if (form.icon !== opened.icon) change.icon = form.icon;
  if (persona !== opened.persona.trim()) change.persona = persona === "" ? null : persona;
  if (form.model !== null && (form.model.provider !== opened.model?.provider || form.model.model !== opened.model?.model)) {
    change.provider = form.model.provider;
    change.model = form.model.model;
    change.effort = form.effort;
  } else if (form.effort !== opened.effort) change.effort = form.effort;
  if (!sameTools(form.tools, opened.tools)) change.toolsAllowed = form.tools;
  if (!sameItems(form.skills, opened.skills)) change.skills = form.skills;
  if (!sameItems(form.mcp, opened.mcp)) change.mcp = form.mcp;
  if (form.liveOn !== opened.liveOn) change.liveOn = form.liveOn;

  return change;
}
