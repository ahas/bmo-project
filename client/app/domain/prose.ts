import type { FormFieldProps } from "@nuxt/ui";

// How a running sentence of this bundle breaks (`docs/design.md`, 「The console surface」). Korean is read by word,
// so a line turns between words rather than inside one: `break-keep` holds the words whole, and a string with no
// space at all — a name, an address — is still let break rather than overflow the box. Standing text and entered
// words take the same rule, as the console holds its own running lines.
export const PROSE = "break-keep [overflow-wrap:anywhere]";

// The words a form field answers under its control, in the library's help slot: the sentence under the control
// breaks as every other running sentence of this bundle does.
export const FIELD_HELP: FormFieldProps["ui"] = { help: PROSE };

/** The one line a list that holds nothing says, centred where its rows would stand. */
export const EMPTY = "py-2 text-center text-sm text-muted";
