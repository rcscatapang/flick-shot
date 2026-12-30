import type { Point } from "./area.ts";

/** Below this distance, the direction is not clear yet. In points. */
const SLOP = 6;
/** The part of its width after which a card goes. */
const FAR = 0.4;

/** One movement of two fingers, until they and the momentum after them rest. */
export type Swipe =
  | { kind: "start"; moved: Point }
  /** `offset` is how far the card is out, in points. */
  | { kind: "follow"; offset: number }
  | { kind: "gone" }
  /** The fingers scroll, or their momentum goes on after the card is gone. */
  | { kind: "ignore" };

export const START: Swipe = { kind: "start", moved: { x: 0, y: 0 } };

/**
 * `by` is how far the fingers moved. `outwards` is 1 if cards leave to the
 * right, and -1 if they leave to the left.
 */
export function swipeBy(
  swipe: Swipe,
  by: Point,
  outwards: 1 | -1,
  width: number,
): Swipe {
  switch (swipe.kind) {
    case "gone":
    case "ignore":
      return { kind: "ignore" };
    case "start": {
      const moved = { x: swipe.moved.x + by.x, y: swipe.moved.y + by.y };
      if (Math.hypot(moved.x, moved.y) < SLOP) return { kind: "start", moved };
      const isSideways = Math.abs(moved.x) > Math.abs(moved.y);
      if (!isSideways) return { kind: "ignore" };
      return follow(moved.x * outwards, width);
    }
    case "follow":
      return follow(swipe.offset + by.x * outwards, width);
  }
}

function follow(offset: number, width: number): Swipe {
  if (offset > width * FAR) return { kind: "gone" };
  return { kind: "follow", offset: Math.max(offset, 0) };
}
