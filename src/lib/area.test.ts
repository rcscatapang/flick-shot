import assert from "node:assert/strict";
import { test } from "node:test";

import {
  areaBetween,
  centeredArea,
  draggedArea,
  dragTo,
  type Drag,
  moveArea,
  resizeArea,
  resizeTo,
} from "./area.ts";

const bounds = { width: 1000, height: 500 };
const area = { x: 100, y: 100, width: 200, height: 100 };

test("a drag in any direction gives the same area", () => {
  const a = { x: 100, y: 100 };
  const b = { x: 300, y: 200 };
  assert.deepEqual(areaBetween(a, b, bounds), area);
  assert.deepEqual(areaBetween(b, a, bounds), area);
});

test("an area that moves during its drag keeps its size, also at the edge", () => {
  const begin: Drag = {
    kind: "resize",
    start: { x: 100, y: 100 },
    pointer: { x: 300, y: 200 },
  };
  const move = (drag: Drag, x: number, keepsSize: boolean) =>
    dragTo(drag, { x, y: 200 }, keepsSize, bounds);
  const atEdge = move(begin, 50, true);
  assert.deepEqual(draggedArea(atEdge, bounds), { ...area, x: 0 });
  assert.deepEqual(draggedArea(move(atEdge, 300, true), bounds), area);
  // Afterwards, the pointer changes the size again.
  const moved = move(begin, 350, true);
  assert.deepEqual(draggedArea(move(moved, 400, false), bounds), {
    ...area,
    x: 150,
    width: 250,
  });
});

test("a locked ratio holds at the edge of the display", () => {
  const right = areaBetween(
    { x: 900, y: 100 },
    { x: 2000, y: 2000 },
    bounds,
    2,
  );
  assert.deepEqual(right, { x: 900, y: 100, width: 100, height: 50 });
  const up = areaBetween({ x: 500, y: 100 }, { x: 0, y: -900 }, bounds, 1);
  assert.deepEqual(up, { x: 400, y: 0, width: 100, height: 100 });
});

test("each handle moves its own edges and leaves the others", () => {
  const to = { x: 350, y: 250 };
  const cases = {
    e: { x: 100, y: 100, width: 250, height: 100 },
    s: { x: 100, y: 100, width: 200, height: 150 },
    se: { x: 100, y: 100, width: 250, height: 150 },
    // Past the opposite edge, the area turns over.
    w: { x: 300, y: 100, width: 50, height: 100 },
    n: { x: 100, y: 200, width: 200, height: 50 },
  } as const;
  for (const [handle, expected] of Object.entries(cases)) {
    assert.deepEqual(
      resizeArea(area, handle as keyof typeof cases, to, bounds),
      expected,
      handle,
    );
  }
});

test("an edge with a locked ratio changes the other side too", () => {
  assert.deepEqual(resizeArea(area, "e", { x: 500, y: 0 }, bounds, 2), {
    x: 100,
    y: 100,
    width: 400,
    height: 200,
  });
});

test("an area never leaves the display", () => {
  assert.deepEqual(moveArea(area, { x: 5000, y: -5000 }, bounds), {
    ...area,
    x: 800,
    y: 0,
  });
  assert.deepEqual(resizeTo(area, { width: 950, height: 9000 }, bounds), {
    x: 50,
    y: 0,
    width: 950,
    height: 500,
  });
});

test("a size with a locked ratio shrinks as a whole", () => {
  const wanted = { width: 4000, height: 2000 };
  assert.deepEqual(resizeTo(area, wanted, bounds, true), {
    x: 0,
    y: 0,
    width: 1000,
    height: 500,
  });
  const square = { width: 600, height: 600 };
  assert.deepEqual(resizeTo(area, square, bounds, true), {
    x: 100,
    y: 0,
    width: 500,
    height: 500,
  });
});

test("a centered area has the ratio and fits in half of the display", () => {
  assert.deepEqual(centeredArea(bounds, null), {
    x: 250,
    y: 125,
    width: 500,
    height: 250,
  });
  assert.deepEqual(centeredArea(bounds, 1), {
    x: 375,
    y: 125,
    width: 250,
    height: 250,
  });
  assert.deepEqual(centeredArea(bounds, 4), {
    x: 250,
    y: 187.5,
    width: 500,
    height: 125,
  });
});
