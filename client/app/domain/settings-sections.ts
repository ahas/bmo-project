// The sections of a project's settings window (`docs/design.md`, 「The console surface」): which of them the reader is
// shown, and which one an opening asks for.

import { reaches } from "./access";

import type { Project } from "../../shared/types";

/** Whether a section is about who and what the project carries, or about the project itself. */
export type SettingsGroup = "people" | "project";

export interface SettingsSection {
  key: string;
  group: SettingsGroup;
  /** The key of its title, the pack's own or the offering bundle's. */
  label: string;
  icon: string;
}

/** Another service's part of the settings, as its bundle offers it. */
export interface SettingsPanel {
  service: string;
  name: string;
  title: string;
}

export const panelKey = (panel: Pick<SettingsPanel, "service" | "name">): string => `panel:${panel.service}/${panel.name}`;

export function settingsSections(project: Project, panels: readonly SettingsPanel[]): SettingsSection[] {
  const manager = reaches(project.access, "manage");
  const managing = manager && project.archivedAt === null;
  const people = (key: string, icon: string): SettingsSection => ({ key, group: "people", label: `project.heading.${key}`, icon });
  const own = (key: string, icon: string): SettingsSection => ({ key, group: "project", label: `project.heading.${key}`, icon });

  return [
    people("members", "i-material-symbols-group-outline"),
    people("supervisors", "i-material-symbols-support-agent"),
    people("workers", "i-material-symbols-smart-toy-outline"),
    people("repositories", "i-material-symbols-code"),
    ...(managing ? [own("identity", "i-material-symbols-badge-outline"), own("tags", "i-material-symbols-sell-outline")] : []),
    ...(project.offers.pipelines ? [own("pipelines", "i-material-symbols-account-tree-outline")] : []),
    ...panels.map((panel) => ({ key: panelKey(panel), group: "project" as const, label: panel.title, icon: "i-material-symbols-extension-outline" })),
    // Archiving, restoring, deleting and handing over: each the manager's or the owner's.
    ...(manager ? [own("keeping", "i-material-symbols-inventory-2-outline")] : [])
  ];
}

/** The section an opening asks for by its key or its group, else the first one shown. */
export function sectionFor(asked: string | null, sections: readonly SettingsSection[]): SettingsSection | undefined {
  return sections.find((one) => one.key === asked) ?? sections.find((one) => one.group === asked) ?? sections[0];
}
