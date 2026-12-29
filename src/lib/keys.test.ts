import assert from "node:assert/strict";
import { test } from "node:test";

import { formatKeys, keysOf } from "./keys.ts";

const none = { ctrlKey: false, altKey: false, shiftKey: false, metaKey: false };

test("pressed keys become the text that Rust stores", () => {
  // Shift+4 types "$" or another sign, depending on the keyboard.
  const event = { ...none, code: "Digit4", ctrlKey: true, shiftKey: true };
  assert.equal(keysOf(event), "Control+Shift+Digit4");
  assert.equal(keysOf({ ...none, code: "ShiftLeft", shiftKey: true }), null);
});

test("keys are shown in the order of macOS menus", () => {
  assert.equal(formatKeys("Control+Alt+Shift+Super+KeyA"), "⌃⌥⇧⌘A");
  assert.equal(formatKeys("Super+Slash"), "⌘/");
  assert.equal(formatKeys("F6"), "F6");
});
