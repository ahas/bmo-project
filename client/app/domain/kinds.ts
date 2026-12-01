import type { Composer } from "vue-i18n";

// What a person reads of a linked thing's kind and the icon it stands by: the bundle's own words where its pack
// names the source's kind, else the source's and the kind's own words.

const ICONS: Record<string, string> = {
  note: "i-material-symbols-sticky-note-2-outline",
  file: "i-material-symbols-draft-outline",
  event: "i-material-symbols-event-outline",
  artifact: "i-material-symbols-article-outline",
  title: "i-material-symbols-movie-outline"
};

/** The words a kind of a source is read by. */
export function kindLabel(t: Composer["t"], te: Composer["te"], source: string, kind: string): string {
  const key = `project.kind.${source}.${kind}`;
  return te(key) ? t(key) : `${source} · ${kind}`;
}

/** The icon a kind stands by. */
export function kindIcon(kind: string): string {
  return ICONS[kind] ?? "i-material-symbols-link";
}
