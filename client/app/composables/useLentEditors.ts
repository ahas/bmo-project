import { inject } from "vue";

import type { Component } from "vue";

// The console's pipeline and preset editors, which a screen borrows under the keys bmo-web's `docs/web.md` names
// (「Lent editors」). Where no console offers one, the screen lists what stands and changes no definition.

export interface EditorOffer {
  component: Component;
}

export const CONSOLE_PIPELINE_EDITOR = "bmo-console-pipeline-editor";
export const CONSOLE_PRESET_EDITOR = "bmo-console-preset-editor";

export function useLentEditors(): { pipelines: EditorOffer | null; presets: EditorOffer | null } {
  return {
    pipelines: inject<EditorOffer | null>(CONSOLE_PIPELINE_EDITOR, null),
    presets: inject<EditorOffer | null>(CONSOLE_PRESET_EDITOR, null)
  };
}
