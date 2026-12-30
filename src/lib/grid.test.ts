import assert from "node:assert/strict";
import { test } from "node:test";

import { neighbor, NOTHING, rowsOf, sectionsOf, select } from "./grid.ts";
import type { CaptureRecord } from "./library.ts";

const NOW = new Date(2026, 11, 29, 9, 0);

function taken(id: number, date: Date): CaptureRecord {
  return {
    id,
    takenAt: date.getTime(),
    mode: "area",
    width: 10,
    height: 10,
    scale: 2,
    version: 0,
    redacted: false,
    kept: true,
  };
}

test("captures are grouped by day, also when an old one was added last", () => {
  const captures = [
    taken(9, new Date(2026, 9, 3)),
    taken(5, new Date(2026, 11, 29, 0, 0)),
    taken(4, new Date(2026, 11, 28, 23, 59)),
    taken(8, new Date(2026, 11, 27, 23, 59)),
    taken(3, new Date(2026, 11, 22)),
    taken(2, new Date(2026, 11, 21, 23, 59)),
  ];
  const sections = sectionsOf(captures, NOW);
  assert.deepEqual(
    sections.map(({ captures }) => captures.map(({ id }) => id)),
    [[5], [4], [8, 3], [2], [9]],
  );
  assert.deepEqual(
    sections.slice(0, 4).map(({ title }) => title),
    ["Today", "Yesterday", "Previous 7 Days", "Previous 30 Days"],
  );
});

test("arrow keys move over the titles and into shorter lines", () => {
  const today = [1, 2, 3, 4, 5].map((id) => taken(id, NOW));
  const older = [6].map((id) => taken(id, NOW));
  // 1 2 3
  // 4 5
  // 6
  const { rows } = rowsOf(
    [
      { title: "Today", captures: today },
      { title: "Yesterday", captures: older },
    ],
    3,
  );
  const steps: [from: number | null, step: [number, number], to: number][] = [
    [null, [1, 0], 1],
    [3, [1, 0], 4],
    [5, [1, 0], 6],
    [6, [1, 0], 6],
    [1, [-1, 0], 1],
    [3, [0, 1], 5],
    [5, [0, 1], 6],
    [6, [0, -1], 4],
    [2, [0, -1], 2],
  ];
  for (const [from, step, to] of steps) {
    assert.equal(neighbor(rows, from, step), to, `${from} ${step}`);
  }
  assert.equal(neighbor([], null, [1, 0]), null);
});

test("Command and Shift change what is chosen", () => {
  const order = [1, 2, 3, 4, 5];
  const plain = { metaKey: false, shiftKey: false };
  const command = { ...plain, metaKey: true };
  const shift = { ...plain, shiftKey: true };
  const four = select(NOTHING, 4, order, plain);
  assert.deepEqual(four.ids, [4]);
  const range = select(four, 2, order, shift);
  assert.deepEqual(range.ids, [2, 3, 4]);
  // A second range starts from the same capture.
  assert.deepEqual(select(range, 5, order, shift).ids, [4, 5]);
  assert.deepEqual(select(range, 3, order, command).ids, [2, 4]);
  assert.deepEqual(select(four, 1, order, command).ids, [4, 1]);
});
