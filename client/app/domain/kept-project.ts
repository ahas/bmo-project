// The project a screen read last, held in memory for the screen that returns to it. It is kept under the console's
// side panel object, made afresh with each signed-in layout, so it never passes to another person.

import type { Project } from "../../shared/types";

const kept = new WeakMap<object, Project>();

export function keepProject(holder: object | null, read: Project): void {
  if (holder !== null) kept.set(holder, read);
}

export function keptProject(holder: object | null, id: string): Project | null {
  const held = holder === null ? undefined : kept.get(holder);
  return held?.id === id ? held : null;
}

export function forgetProject(holder: object | null, id: string): void {
  if (holder !== null && keptProject(holder, id) !== null) kept.delete(holder);
}
