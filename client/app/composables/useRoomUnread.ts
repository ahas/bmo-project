import { inject } from "vue";

// The console's unread counts of rooms (bmo-ui's `docs/console-bundles.md`, how a bundle mounts): the reader's
// unread messages by room, kept current by the console. Where the console offers none, no room has a count.

interface RoomUnread {
  counts: (rooms: () => readonly (number | string)[]) => Readonly<Record<string, number>>;
}

/** The key the console offers its unread counts under. */
const ROOM_UNREAD_KEY = "bmo-console-room-unread";

export function useRoomUnread(rooms: () => readonly string[]): Readonly<Record<string, number>> {
  return inject<RoomUnread | null>(ROOM_UNREAD_KEY, null)?.counts(rooms) ?? {};
}
