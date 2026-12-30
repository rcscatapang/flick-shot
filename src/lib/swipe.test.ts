import assert from "node:assert/strict";
import { test } from "node:test";

import { START, swipeBy, type Swipe } from "./swipe.ts";

const WIDTH = 200;

function swipe(moves: [x: number, y: number][], outwards: 1 | -1 = -1): Swipe {
  let now = START;
  for (const [x, y] of moves) now = swipeBy(now, { x, y }, outwards, WIDTH);
  return now;
}

test("a card follows the fingers, and goes once it is far enough out", () => {
  assert.deepEqual(swipe([[-50, 3]]), { kind: "follow", offset: 50 });
  assert.deepEqual(
    swipe([
      [-50, 3],
      [-30, 0],
    ]),
    { kind: "follow", offset: 80 },
  );
  assert.deepEqual(
    swipe([
      [-50, 3],
      [-31, 0],
    ]),
    { kind: "gone" },
  );
  assert.deepEqual(
    swipe(
      [
        [50, 0],
        [31, 0],
      ],
      1,
    ),
    { kind: "gone" },
  );
});

test("a card does not leave to the middle of the screen", () => {
  assert.deepEqual(swipe([[150, 0]]), { kind: "follow", offset: 0 });
});

test("scrolling the stack moves no card, also when it drifts sideways", () => {
  assert.deepEqual(
    swipe([
      [-5, 20],
      [-150, 0],
    ]),
    { kind: "ignore" },
  );
});

test("the momentum of a swipe does not take the next card with it", () => {
  assert.deepEqual(
    swipe([
      [-90, 0],
      [-90, 0],
      [-90, 0],
    ]),
    { kind: "ignore" },
  );
});
