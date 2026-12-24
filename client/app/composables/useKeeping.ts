import { useI18n } from "vue-i18n";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useProject } from "./useProject";

import type { Project } from "../../shared/types";

/** Runs an act under its name once it is to be made, so a screen can show it under way. */
export type Busied = (name: string, run: () => Promise<boolean>) => Promise<boolean>;

/** Archiving, restoring and deleting a project, each asked first where it is to be; each answers whether it went
 *  through, and what follows is the caller's. */
export function useKeeping(busied: Busied) {
  const { t } = useI18n();
  const { api, attempt } = useProject();

  async function archive(project: Project): Promise<boolean> {
    if (!(await askQuestion({ title: t("project.question.archive"), item: project.name, effect: t("project.question.archive_effect"), confirm: t("project.action.archive") }))) return false;
    return busied("archive", () => attempt(() => api.archive(project.id)));
  }

  async function restore(project: Project): Promise<boolean> {
    return busied("restore", () => attempt(() => api.restore(project.id)));
  }

  async function remove(project: Project): Promise<boolean> {
    if (!(await askQuestion({ title: t("project.question.delete"), item: project.name, effect: t("project.question.delete_effect"), confirm: t("project.action.delete") }))) return false;
    return busied("delete", () => attempt(() => api.remove(project.id)));
  }

  return { archive, restore, remove };
}
