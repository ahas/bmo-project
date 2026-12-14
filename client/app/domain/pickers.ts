import { relayAddress } from "bmo-ui/app/domain/relay";

import { SERVICE } from "../composables/useProject";

import type { AvatarProps, SelectMenuProps } from "@nuxt/ui";
import type { Project } from "../../shared/types";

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

// A project's face: its picture through the console's relay, the address changing with each picture put so a cached
// one is not drawn again, else the face its name stands by.
export function projectFace(project: Project): AvatarProps {
  if (project.pictureAt === null) return faceOf(project.name);

  return faceOf(project.name, { picture: relayAddress(SERVICE, `/projects/${encodeURIComponent(project.id)}/picture?v=${project.pictureAt}`) });
}
