export interface Point {
  x: number;
  y: number;
}

/** In points, from the top left of the display. */
export interface Area extends Point {
  width: number;
  height: number;
}

/** The area between two corners, dragged in any direction. */
export function areaBetween(from: Point, to: Point): Area {
  return {
    x: Math.min(from.x, to.x),
    y: Math.min(from.y, to.y),
    width: Math.abs(to.x - from.x),
    height: Math.abs(to.y - from.y),
  };
}
