// The project's goals as the headings of the console's job queue panel (`docs/design.md`, 「The console surface」):
// those under way first, then the planned, then the done ones standing folded, each with what may be done to it.

import { countText } from "bmo-ui/app/domain/numbers";

import type { LentAction, LentGroup } from "../composables/useTodoPanel";
import type { Goal, GoalState } from "../../shared/types";

const DAY = 86_400_000;
const STATES: GoalState[] = ["active", "planned", "done"];

export type Translate = (key: string, named?: Record<string, unknown>) => string;

export interface GoalActs {
  raise: (goal: Goal) => void;
  edit: (goal: Goal) => void;
  setState: (goal: Goal, state: GoalState) => void;
  remove: (goal: Goal) => void;
}

/** How many of the goal's items are not done. */
export function itemsLeft(goal: Goal): number {
  return goal.progress.total - goal.progress.done;
}

function dueWord(due: number | null, t: Translate, now: number): string {
  if (due === null) return "";
  const left = Math.ceil((due - now) / DAY);
  if (left === 0) return t("project.due.today");
  return left > 0 ? t("project.due.left", { n: countText(left) }) : t("project.due.past");
}

function progressWord({ done, total }: Goal["progress"]): string {
  return total === 0 ? "" : `${countText(done)}/${countText(total)} ${countText(Math.round((done / total) * 100))}%`;
}

function menuOf(goal: Goal, t: Translate, acts: GoalActs): LentAction[] {
  return [
    ...(goal.state === "done" ? [] : [{ label: t("project.action.new_job"), icon: "i-material-symbols-add", onSelect: () => acts.raise(goal) }]),
    { label: t("project.action.edit"), icon: "i-material-symbols-edit-outline", onSelect: () => acts.edit(goal) },
    ...STATES.filter((state) => state !== goal.state).map((state) => ({
      label: t("project.action.set_state", { state: t(`project.goal_state.${state}`) }),
      icon: "i-material-symbols-flag-outline",
      onSelect: () => acts.setState(goal, state)
    })),
    { label: t("project.action.remove_goal"), icon: "i-material-symbols-delete-outline", onSelect: () => acts.remove(goal) }
  ];
}

export function goalGroups(goals: readonly Goal[], options: { t: Translate; now: number; acts: GoalActs | null }): LentGroup[] {
  const { t, now, acts } = options;
  return STATES.flatMap((state) => goals.filter((goal) => goal.state === state)).map((goal) => {
    const repositories = goal.repositories.length === 0 ? t("project.label.all_repositories") : goal.repositories.join(", ");
    return {
      value: goal.id,
      title: goal.title,
      line: [t(`project.goal_state.${goal.state}`), dueWord(goal.dueAt, t, now), progressWord(goal.progress)].filter(Boolean).join(" · "),
      detail: [goal.why, `${t("project.label.goal_repositories")}: ${repositories}`].filter(Boolean).join("\n"),
      folded: goal.state === "done",
      ...(acts === null ? {} : { menu: menuOf(goal, t, acts) })
    };
  });
}
