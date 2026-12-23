// What a person reads of a linked thing's kind and the service it comes from, and the icon it stands by: all as the
// attached services announce them (`docs/design.md`, 「Sources」). A service that is not attached announces nothing, so
// its things stand by their keys and a plain link icon.

import type { Names, Source, SourceKind } from "../../shared/types";

const LINK_ICON = "i-material-symbols-link";

/** The name in the reader's language, else in English, else in any. */
export function named(names: Names, locale: string): string | undefined {
  return names[locale] ?? names[locale.split("-")[0] ?? ""] ?? names.en ?? Object.values(names)[0];
}

export function kindOf(sources: readonly Source[], source: string, kind: string): SourceKind | undefined {
  return sources.find((one) => one.name === source)?.kinds.find((one) => one.kind === kind);
}

export function kindLabel(sources: readonly Source[], locale: string, source: string, kind: string): string {
  const held = kindOf(sources, source, kind);
  return (held && named(held.name, locale)) || `${source} · ${kind}`;
}

export function sourceLabel(sources: readonly Source[], locale: string, source: string): string {
  const held = sources.find((one) => one.name === source);
  return (held && named(held.label, locale)) || source;
}

export function kindIcon(sources: readonly Source[], source: string, kind: string): string {
  return kindOf(sources, source, kind)?.icon || LINK_ICON;
}
