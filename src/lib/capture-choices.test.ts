import assert from "node:assert/strict";
import { test } from "node:test";

import { savedCaptureChoices } from "./capture-choices.ts";

test("only choices that this version knows come back", (t) => {
  let stored: string | null = null;
  // Node has no storage of its own.
  const storage = { getItem: () => stored };
  Object.defineProperty(globalThis, "localStorage", {
    value: storage,
    configurable: true,
  });
  t.after(() => Reflect.deleteProperty(globalThis, "localStorage"));
  const defaults = { mode: "area", ratio: null };
  const cases: [string | null, object][] = [
    [null, defaults],
    ["{", defaults],
    ["null", defaults],
    ['{"mode":"window","ratio":"16:9"}', { mode: "window", ratio: "16:9" }],
    ['{"mode":"video","ratio":"1:1"}', { mode: "area", ratio: "1:1" }],
    [
      '{"mode":"fullscreen","ratio":"Free"}',
      { mode: "fullscreen", ratio: null },
    ],
    ['{"ratio":"toString"}', defaults],
  ];
  for (const [saved, expected] of cases) {
    stored = saved;
    assert.deepEqual(savedCaptureChoices(), expected, String(saved));
  }
});
