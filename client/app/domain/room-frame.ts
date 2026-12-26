// The address of the console's room page a project's screen frames (bmo-web's `docs/web.md`, 「A room embedded」).

/** A message the screen's address named, and the project whose room is to be gone to it. */
export type RoomTarget = { project: string; at: string };

export function roomAddress(base: string, room: string, color: string, back: boolean, at: string | null): string {
  return `${base}/rooms/${encodeURIComponent(room)}?embed=1&color=${color}${back ? "&back=1" : ""}${at === null ? "" : `&at=${encodeURIComponent(at)}`}`;
}
