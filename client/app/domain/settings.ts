// What a supervisor settings form holds beside what was read, and the change it makes (`docs/api.md`, 「A
// supervisor's settings in a project」).

import type { ExtensionChange, ModelChoice, SettingExtension, SupervisorModels, SupervisorSettings, SupervisorSettingsChange } from "../../shared/types";

/** The form's values: null follows the supervisor, and `skills` and `mcp` hold what the room does with each item. */
export interface SettingsForm {
  instructions: string;
  model: ModelChoice | null;
  effort: string | null;
  skills: ExtensionChange[];
  mcp: ExtensionChange[];
}

export function formOf(read: SupervisorSettings): SettingsForm {
  return {
    instructions: read.instructions ?? "",
    model: read.origins.model === "own" ? read.model.value : null,
    effort: read.origins.effort === "own" ? read.effort.value : null,
    skills: read.skills.map((item) => item.change),
    mcp: read.mcp.map((item) => item.change)
  };
}

/** Whether the room's sessions are handed `item` under `change`. */
export function handed(item: SettingExtension, change: ExtensionChange): boolean {
  return change === "added" || (item.supervisor && change !== "removed");
}

/** What the room does with `item` where it is to be `on`. */
export function changeFor(item: SettingExtension, on: boolean): ExtensionChange {
  if (on === item.supervisor) return null;
  return on ? "added" : "removed";
}

/** The effort a room naming none runs `choice` at: the supervisor's where the model takes it, else null for the
 * model's own default. Before the models are read, the supervisor's. */
export function followedEffort(read: SupervisorSettings, models: SupervisorModels | null, choice: ModelChoice | null): string | null {
  const effort = read.effort.supervisor;
  const held = models?.providers.find((one) => one.provider === choice?.provider)?.models.find((model) => model.id === choice?.model);

  return held === undefined || held.efforts.includes(effort) ? effort : null;
}

function extensions(items: SettingExtension[], changes: ExtensionChange[]): SupervisorSettingsChange["skills"] {
  const under = (change: ExtensionChange) => items.filter((_, at) => changes[at] === change).map(({ name, builtIn }) => ({ name, builtIn }));
  const added = under("added");
  const removed = under("removed");
  return added.length + removed.length === 0 ? null : { added, removed };
}

/** The fields `form` changes from what was read, and no other. */
export function changeOf(read: SupervisorSettings, form: SettingsForm): SupervisorSettingsChange {
  const was = formOf(read);
  const change: SupervisorSettingsChange = {};
  const instructions = form.instructions.trim();

  if (instructions !== was.instructions.trim()) change.instructions = instructions === "" ? null : instructions;
  if (form.model?.provider !== was.model?.provider || form.model?.model !== was.model?.model) {
    change.provider = form.model?.provider ?? null;
    change.model = form.model?.model ?? null;
  }
  if (form.effort !== was.effort) change.effort = form.effort;
  if (form.skills.join() !== was.skills.join()) change.skills = extensions(read.skills, form.skills);
  if (form.mcp.join() !== was.mcp.join()) change.mcp = extensions(read.mcp, form.mcp);

  return change;
}
