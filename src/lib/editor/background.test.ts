import assert from "node:assert/strict";
import { test } from "node:test";

import { balancedArea, DEFAULT_BACKGROUND, frameOf } from "./background.ts";

/** White pixels, with black ones from `left`, `top` up to `right`, `bottom`. */
function imageWith(
  width: number,
  height: number,
  [left, top, right, bottom]: [number, number, number, number],
) {
  const pixels = new Uint8ClampedArray(width * height * 4).fill(255);
  for (let y = top; y < bottom; y++) {
    for (let x = left; x < right; x++) {
      pixels.fill(0, (y * width + x) * 4, (y * width + x) * 4 + 3);
    }
  }
  return balancedArea(pixels, { width, height });
}

test("uneven space around the content becomes even", () => {
  // The space is 2 left, 3 above, 6 right, and 5 below.
  assert.deepEqual(imageWith(20, 20, [2, 3, 14, 15]), {
    x: 0,
    y: 1,
    width: 16,
    height: 16,
  });
});

test("an image of one color stays whole", () => {
  const whole = { x: 0, y: 0, width: 5, height: 4 };
  assert.deepEqual(imageWith(5, 4, [0, 0, 0, 0]), whole);
});

test("a side that the content touches stays as it is", () => {
  // The content touches the bottom. The other spaces are 2, 4, and 6.
  assert.deepEqual(imageWith(20, 20, [2, 4, 14, 20]), {
    x: 0,
    y: 2,
    width: 16,
    height: 18,
  });
});

test("a ratio adds room only where it is missing, and the image moves in it", () => {
  const background = {
    ...DEFAULT_BACKGROUND,
    padding: 10,
    ratio: 2,
    align: { x: 1, y: 0.5 },
  };
  const frame = frameOf({ width: 100, height: 100 }, background, 2);
  assert.deepEqual([frame.width, frame.height], [280, 140]);
  assert.deepEqual(frame.image, { x: 160, y: 20, width: 100, height: 100 });
  const tall = frameOf(
    { width: 100, height: 100 },
    { ...background, ratio: 0.5 },
    2,
  );
  assert.deepEqual([tall.width, tall.height], [140, 280]);
});
