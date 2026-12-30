import assert from "node:assert/strict";
import { test } from "node:test";

import { DEFAULT_BACKGROUND } from "./background.ts";
import {
  addAnnotation,
  counterNumber,
  createDocument,
  flip,
  hasRedactions,
  redactedAreas,
  removeAnnotation,
  rotate,
  type Annotation,
  type Document,
} from "./document.ts";
import { handleShift, isGrabbed, isHit, moveHandle } from "./geometry.ts";
import { record, redo, startHistory, undo } from "./history.ts";
import { parseDocument } from "./parse.ts";
import { mixBlocks } from "./redaction.ts";
import { COUNTERS, FONTS, sizeFrom, sizeOf } from "./sizes.ts";
import { hasColor, hasSize, lookFor, type Choices } from "./tools.ts";

const common = { color: "#ff0000", size: 1 };
const redaction: Annotation = {
  ...common,
  id: 1,
  kind: "redaction",
  method: "solid",
  seed: 1,
  area: { x: 10, y: 20, width: 30, height: 5 },
};

function documentWith(...annotations: Annotation[]): Document {
  return { ...createDocument({ width: 100, height: 60 }), annotations };
}

test("a redaction follows the content through a rotation and a flip", () => {
  const document = documentWith(redaction);
  // Turned clockwise, the left edge becomes the top edge.
  assert.deepEqual(redactedAreas(rotate(document)), [
    { x: 35, y: 10, width: 5, height: 30 },
  ]);
  assert.deepEqual(redactedAreas(flip(document)), [
    { x: 60, y: 20, width: 30, height: 5 },
  ]);
  // The image itself turns the same way.
  assert.deepEqual(rotate(document).orientation, { turns: 1, flipped: false });
  assert.deepEqual(flip(rotate(document)).orientation, {
    turns: 3,
    flipped: true,
  });
});

test("rotations and flips can be taken back", () => {
  const document: Document = {
    ...documentWith(redaction, {
      ...common,
      id: 2,
      kind: "text",
      text: "a",
      style: "plain",
      area: { x: 5, y: 6, width: 8, height: 4 },
    }),
    crop: { x: 1, y: 2, width: 50, height: 40 },
  };
  assert.deepEqual(flip(flip(document)), document);
  assert.deepEqual(rotate(rotate(rotate(rotate(document)))), document);
  // Rotate, flip, rotate, flip ends where it started.
  assert.deepEqual(flip(rotate(flip(rotate(document)))), document);
});

test("redacted pixels count from the crop and touch every part of the area", () => {
  const document = {
    ...documentWith(
      { ...redaction, area: { x: 9.6, y: 20.2, width: 30, height: 5 } },
      {
        ...redaction,
        id: 2,
        area: { x: 30.6, y: 20.8, width: 4.8, height: 5 },
      },
    ),
    crop: { x: 20, y: 10, width: 50, height: 40 },
  };
  assert.deepEqual(redactedAreas(document), [
    { x: 0, y: 10, width: 20, height: 6 },
    { x: 10, y: 10, width: 6, height: 6 },
  ]);
});

test("a redaction outside of the crop still counts as one", () => {
  const document = {
    ...documentWith(redaction),
    crop: { x: 50, y: 0, width: 50, height: 60 },
  };
  // The export has nothing to cover, but the original still has the content.
  assert.deepEqual(redactedAreas(document), []);
  assert.equal(hasRedactions(document), true);
  assert.equal(hasRedactions(documentWith()), false);
});

test("deleting a counter renumbers the ones after it", () => {
  const counter = (id: number): Annotation => ({
    ...common,
    id,
    kind: "counter",
    at: { x: id, y: id },
  });
  const document = documentWith(counter(1), counter(2), redaction, counter(3));
  assert.equal(counterNumber(document, 3), 3);
  assert.equal(counterNumber(removeAnnotation(document, 2), 3), 2);
});

test("undo goes back to the start, and redo to the last change", () => {
  const start = documentWith();
  const changed = addAnnotation(start, redaction);
  const history = record(startHistory(start), changed);
  assert.equal(undo(undo(history)).present, start);
  assert.equal(redo(undo(history)).present, changed);
  // A new change ends the old future.
  const other = record(undo(history), documentWith());
  assert.equal(redo(other).present, other.present);
});

test("a click inside an outline goes to what is below it", () => {
  const area = { x: 0, y: 0, width: 100, height: 100 };
  const outline: Annotation = { ...common, id: 1, kind: "rectangle", area };
  assert.equal(isHit(outline, { x: 50, y: 50 }, 1, 3), false);
  assert.equal(isHit(outline, { x: 99, y: 50 }, 1, 3), true);
  assert.equal(
    isHit({ ...outline, kind: "filled" }, { x: 50, y: 50 }, 1, 3),
    true,
  );
  assert.equal(
    isHit({ ...outline, kind: "ellipse" }, { x: 2, y: 2 }, 1, 3),
    false,
  );
});

test("a click finds a curved arrow on the curve, not on the straight line", () => {
  const arrow: Annotation = {
    ...common,
    id: 1,
    kind: "arrow",
    from: { x: 0, y: 0 },
    to: { x: 100, y: 0 },
    bend: { x: 50, y: 40 },
  };
  assert.equal(isHit(arrow, { x: 50, y: 40 }, 1, 3), true);
  assert.equal(isHit(arrow, { x: 50, y: 0 }, 1, 3), false);
});

test("a drawing tool moves a mark, but draws on what covers an area", () => {
  const area = { x: 0, y: 0, width: 10, height: 10 };
  const outline: Annotation = { ...common, id: 2, kind: "rectangle", area };
  assert.equal(isGrabbed(outline, "arrow", false), true);
  assert.equal(isGrabbed(redaction, "arrow", false), false);
  assert.equal(isGrabbed(redaction, "arrow", true), true);
  assert.equal(isGrabbed(redaction, "select", false), true);
  assert.equal(isGrabbed(outline, "pencil", true), false);
});

test("a size between two steps becomes the same pixels again", () => {
  for (const pixels of [28, 40, 64, 112]) {
    assert.equal(sizeOf(FONTS, sizeFrom(FONTS, pixels, 2), 2), pixels);
  }
  assert.equal(sizeFrom(FONTS, 1, 2), 1);
  assert.equal(sizeFrom(FONTS, 999, 2), 5);
});

test("a corner scales text, and the opposite corner stays", () => {
  const text: Annotation = {
    ...common,
    id: 1,
    kind: "text",
    text: "a",
    style: "plain",
    area: { x: 100, y: 100, width: 40, height: 20 },
  };
  const bounds = { width: 500, height: 500 };
  const drag = (x: number, y: number) =>
    moveHandle(text, "nw", { x, y }, bounds, false, 1);
  // Twice the 14 points of the smallest size.
  assert.deepEqual(drag(60, 80), {
    ...text,
    size: sizeFrom(FONTS, 28, 1),
    area: { x: 60, y: 80, width: 80, height: 40 },
  });
  // Straight inward makes it smaller too.
  const large = { ...text, size: 5 };
  const smaller = moveHandle(large, "se", { x: 130, y: 120 }, bounds, false, 1);
  assert.equal(smaller.size, sizeFrom(FONTS, 56 * 0.8, 1));
  // It is already the smallest.
  assert.deepEqual(drag(135, 118), text);
});

test("a corner scales a counter around its middle", () => {
  const at = { x: 100, y: 100 };
  const counter: Annotation = {
    ...common,
    id: 1,
    kind: "counter",
    size: 3,
    at,
  };
  const bounds = { width: 500, height: 500 };
  const drag = (x: number, y: number) =>
    moveHandle(counter, "se", { x, y }, bounds, false, 1);
  assert.deepEqual(drag(123, 123), { ...counter, size: 4 });
  // Straight inward, from a radius of 17 points.
  assert.deepEqual(drag(109, 117), {
    ...counter,
    size: sizeFrom(COUNTERS, 13, 1),
  });
});

test("handles leave room to press a small mark, and stay on a large one", () => {
  const small = { width: 12, height: 20 };
  assert.deepEqual(handleShift("nw", small), { x: -12, y: -8 });
  assert.deepEqual(handleShift("e", small), { x: 12, y: 0 });
  assert.deepEqual(handleShift("bend", small), { x: 0, y: 0 });
  const large = { width: 100, height: 100 };
  assert.deepEqual(handleShift("se", large), { x: 0, y: 0 });
});

test("a tool keeps its own size, and the others use the shared one", () => {
  // Older versions of Flick saved one size for every tool.
  const choices: Choices = {
    color: "#ff0000",
    size: 4,
    sizes: { arrow: 2 },
    textStyle: "plain",
    method: "solid",
  };
  assert.equal(lookFor(choices, "arrow").size, 2);
  assert.equal(lookFor(choices, "text").size, 4);
});

test("a redaction has a color, or blocks with a size", () => {
  assert.equal(hasColor("redaction", "solid"), true);
  assert.equal(hasColor("redaction", "pixelate"), false);
  assert.equal(hasSize("redaction", "solid"), false);
  assert.equal(hasSize("redaction", "pixelate"), true);
  assert.equal(hasSize("filled", "pixelate"), false);
});

test("mixed blocks are opaque and do not follow from the content alone", () => {
  const pixels = new Uint8ClampedArray(10 * 10 * 4).fill(128);
  const first = mixBlocks(pixels, 10, 10, 4, 1);
  assert.deepEqual([first.columns, first.rows], [3, 3]);
  const parts = (offset: number) =>
    Array.from({ length: 9 }, (_, index) => first.blocks[index * 4 + offset]);
  assert.deepEqual(new Set(parts(3)), new Set([255]));
  // The content has one color, but the blocks differ.
  assert.ok(new Set(parts(0)).size > 1);
  assert.deepEqual(mixBlocks(pixels, 10, 10, 4, 1).blocks, first.blocks);
  assert.notDeepEqual(mixBlocks(pixels, 10, 10, 4, 2).blocks, first.blocks);
});

test("a saved document is read again, and a damaged one is refused", () => {
  const document = {
    ...rotate(documentWith(redaction)),
    background: DEFAULT_BACKGROUND,
  };
  const image = { width: 100, height: 60 };
  assert.deepEqual(parseDocument(JSON.stringify(document), image), document);

  const damaged: object[] = [
    { version: 2 },
    { size: { width: 100, height: 60 } },
    { orientation: { turns: 5, flipped: false } },
    { crop: { x: 0, y: 0, width: 61, height: 10 } },
    { outputScale: 0 },
    { background: { ...DEFAULT_BACKGROUND, padding: 1e9 } },
    {
      background: {
        ...DEFAULT_BACKGROUND,
        fill: { kind: "color", color: "x" },
      },
    },
    {
      background: {
        ...DEFAULT_BACKGROUND,
        fill: { kind: "image", source: "https://a.b/c.png", from: "desktop" },
      },
    },
    { annotations: [{ ...redaction, kind: "unknown" }] },
    { annotations: [{ ...redaction, kind: "pencil", points: [] }] },
    {
      annotations: [
        {
          ...redaction,
          kind: "image",
          orientation: { turns: 0, flipped: false },
          source: "https://a.b/c.png",
        },
      ],
    },
    {
      annotations: [
        { ...redaction, area: { x: 0, y: 0, width: null, height: 1 } },
      ],
    },
    {
      annotations: [
        { ...redaction, area: { x: 9, y: 9, width: -5, height: 1 } },
      ],
    },
    { annotations: [{ ...redaction, color: "url(x)" }] },
    { annotations: [{ ...redaction, size: 5.5 }] },
  ];
  for (const change of damaged) {
    const json = JSON.stringify({ ...document, ...change });
    assert.throws(() => parseDocument(json, image), /damaged/, json);
  }
});
