import { describe, expect, test } from "bun:test";
import { nextTick, ref } from "vue";

import { useCarryHold } from "../app/composables/useCarryHold";

describe("the hold on a carried list", () => {
  test("a change that comes while a row is carried shows once the row is down", async () => {
    const rows = ref(["a", "b"]);
    const { value, hold } = useCarryHold(() => rows.value);

    hold(true);
    rows.value = ["b"];
    expect(value.value).toEqual(["a", "b"]);
    hold(false);
    expect(value.value).toEqual(["a", "b"]);
    await nextTick();
    expect(value.value).toEqual(["b"]);
  });
});
