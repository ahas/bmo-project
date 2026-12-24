import { inject } from "vue";

import type { AvatarProps } from "@nuxt/ui";

// The console's pictures of supervisors (bmo-web's `docs/web.md`, "Agent faces"): a supervisor's picture by its
// registration name. Where the console offers none, no supervisor has a picture.

interface AgentFaces {
  face: (name: string, label: string) => AvatarProps | null;
}

/** The key the console offers its supervisors' pictures under. */
const AGENT_FACES_KEY = "bmo-console-agent-faces";

export function useAgentFaces(): AgentFaces["face"] {
  const offer = inject<AgentFaces | null>(AGENT_FACES_KEY, null);

  return (name, label) => offer?.face(name, label) ?? null;
}
