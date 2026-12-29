import assert from "node:assert/strict";
import { test } from "node:test";

import {
  balancedArea,
  DEFAULT_BACKGROUND,
  frameOf,
  isTooLarge,
} from "./background.ts";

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

test("almost the same color is still empty space", () => {
  const pixels = new Uint8ClampedArray(9 * 4).fill(255);
  pixels.fill(0, 4 * 4, 5 * 4);
  pixels.fill(250, 0, 4);
  const whole = { x: 0, y: 0, width: 3, height: 3 };
  assert.deepEqual(balancedArea(pixels, whole), whole);
  // One more empty column on the right, which is cut.
  const wide = new Uint8ClampedArray(12 * 4).fill(255);
  wide.fill(0, 5 * 4, 6 * 4);
  wide.fill(250, 0, 4);
  assert.deepEqual(balancedArea(wide, { width: 4, height: 3 }), whole);
});

test("corners are never rounder than half of a side", () => {
  const background = { ...DEFAULT_BACKGROUND, radius: 40 };
  assert.equal(frameOf({ width: 300, height: 30 }, background, 2).radius, 15);
  assert.equal(frameOf({ width: 300, height: 200 }, background, 2).radius, 80);
});

test("a ratio that a long capture cannot have is too large", () => {
  const long = { width: 1200, height: 30_000 };
  const wide = { ...DEFAULT_BACKGROUND, ratio: 16 / 9 };
  assert.equal(isTooLarge(frameOf(long, wide, 2)), true);
  assert.equal(isTooLarge(frameOf(long, DEFAULT_BACKGROUND, 2)), false);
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
