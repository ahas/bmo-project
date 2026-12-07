// The project's views, each a tab of the right panel beside its room (`docs/design.md`, 「The console surface」), in
// the order they stand, each with the icon the folded panel shows it by.

export const VIEWS = ["overview", "notices", "goals", "todos", "items", "issues", "artifacts", "people", "settings"] as const;

export type ProjectView = (typeof VIEWS)[number];

export const VIEW_ICONS: Record<ProjectView, string> = {
  overview: "i-material-symbols-info-outline",
  notices: "i-material-symbols-notifications-outline",
  goals: "i-material-symbols-flag-outline",
  todos: "i-material-symbols-checklist-rtl",
  items: "i-material-symbols-link",
  issues: "i-material-symbols-error-outline",
  artifacts: "i-material-symbols-article-outline",
  people: "i-material-symbols-group-outline",
  settings: "i-material-symbols-settings-outline"
};
