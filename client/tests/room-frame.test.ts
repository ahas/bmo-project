import { expect, test } from "bun:test";

import { roomAddress } from "../app/domain/room-frame";

test("the framed room's address carries the message the screen was asked for", () => {
  expect(roomAddress("/bmo", "-77", "teal", false, null)).toBe("/bmo/rooms/-77?embed=1&color=teal");
  expect(roomAddress("/bmo", "77", "teal", true, "12&embed=0")).toBe("/bmo/rooms/77?embed=1&color=teal&back=1&at=12%26embed%3D0");
});
