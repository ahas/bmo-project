import { relayAddress } from "bmo-ui/app/domain/relay";

import { SERVICE } from "../composables/useProject";

import type { AvatarProps, SelectMenuProps } from "@nuxt/ui";
import type { Project, ProjectColor } from "../../shared/types";

// How a list dropped from one of this repository's pickers stands (`docs/design.md`, 「The console surface」). The
// console lets a dropped list grow as wide as its longest item; a picker's list is held to the width of the field
// it drops from, so a line longer than that field is cut rather than standing wider.

export const PICKER_LIST: SelectMenuProps["ui"] = {
  content: "w-(--reka-combobox-trigger-width)",
  group: "w-full min-w-0",
  viewport: "overflow-x-hidden",
  itemLabel: "truncate",
  itemDescription: "truncate"
};

// The face a name stands by, as the console stands a face: the picture where one is shown to the reader, failing
// that the first letter of the name, failing that the mark of its kind. Nothing here asks for a picture: a list
// hands one in once the road it reads its choices from begins to answer one, and the row needs no change for it.
export function faceOf(name: string, options: { picture?: string; icon?: string } = {}): AvatarProps {
  const initial = name.trim().slice(0, 1);
  if (options.picture !== undefined) return { src: options.picture, alt: name };
  if (initial === "") return options.icon === undefined ? { text: "?", alt: name } : { icon: options.icon, alt: name };

  return { text: initial, alt: name };
}

// Written whole, so the bundle's stylesheet carries each class.
const PROJECT_TONES: Record<ProjectColor, string> = {
  red: "bg-red-700",
  orange: "bg-orange-700",
  amber: "bg-amber-700",
  emerald: "bg-emerald-700",
  teal: "bg-teal-700",
  sky: "bg-sky-700",
  violet: "bg-violet-700",
  pink: "bg-pink-700"
};

// A tag's chip, its words white on its tone in either theme; written whole as above.
export const TAG_TONES: Record<ProjectColor, string> = {
  red: "bg-red-700 text-white",
  orange: "bg-orange-700 text-white",
  amber: "bg-amber-700 text-white",
  emerald: "bg-emerald-700 text-white",
  teal: "bg-teal-700 text-white",
  sky: "bg-sky-700 text-white",
  violet: "bg-violet-700 text-white",
  pink: "bg-pink-700 text-white"
};

// A project's face: its picture through the console's relay, the address changing with each picture put so a cached
// one is not drawn again, else the face its name stands by in the project's own colour.
export function projectFace(project: Project): AvatarProps {
  // The letter takes the filled circle's white rather than the muted colour of an avatar's fallback.
  if (project.pictureAt === null) return { ...faceOf(project.name), class: `${PROJECT_TONES[project.color]} text-white`, ui: { fallback: "text-inherit" } };

  return faceOf(project.name, { picture: relayAddress(SERVICE, `/projects/${encodeURIComponent(project.id)}/picture?v=${project.pictureAt}`) });
}
