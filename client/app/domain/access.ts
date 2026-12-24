import type { Permission } from "../../shared/types";

const ORDER: Permission[] = ["read", "edit", "manage", "owner"];

/** Whether `held` reaches `need`. */
export function reaches(held: Permission | undefined, need: Permission): boolean {
  return held !== undefined && ORDER.indexOf(held) >= ORDER.indexOf(need);
}
