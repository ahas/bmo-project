import { inject } from "vue";

import type { Component } from "vue";

// The console's pipeline editor, which a screen borrows under the key bmo-web's `docs/web.md` names
// (「Lent editors」). Where no console offers one, the screen lists what stands and changes no definition.

export interface EditorOffer {
  component: Component;
}

export const CONSOLE_PIPELINE_EDITOR = "bmo-console-pipeline-editor";

export function usePipelineEditor(): EditorOffer | null {
  return inject<EditorOffer | null>(CONSOLE_PIPELINE_EDITOR, null);
}
