export interface Point {
  x: number;
  y: number;
}

export interface Size {
  width: number;
  height: number;
}

/** In points, from the top left of the display. */
export interface Area extends Point, Size {}

export const HANDLES = ["nw", "n", "ne", "e", "se", "s", "sw", "w"] as const;
export type Handle = (typeof HANDLES)[number];

/**
 * The area between two corners, dragged in any direction and kept inside
 * `bounds`. `ratio` is width divided by height.
 */
export function areaBetween(
  anchor: Point,
  to: Point,
  bounds: Size,
  ratio: number | null = null,
): Area {
  const leftwards = to.x < anchor.x;
  const upwards = to.y < anchor.y;
  const space = {
    width: leftwards ? anchor.x : bounds.width - anchor.x,
    height: upwards ? anchor.y : bounds.height - anchor.y,
  };
  let width = Math.min(Math.abs(to.x - anchor.x), space.width);
  let height = Math.min(Math.abs(to.y - anchor.y), space.height);
  if (ratio) {
    width = Math.min(
      Math.max(width, height * ratio),
      space.width,
      space.height * ratio,
    );
    height = width / ratio;
  }
  return {
    x: leftwards ? anchor.x - width : anchor.x,
    y: upwards ? anchor.y - height : anchor.y,
    width,
    height,
  };
}

/** What the pointer does while a person picks an area. */
export type Drag =
  | { kind: "hover"; pointer: Point | null }
  | { kind: "resize"; start: Point; pointer: Point }
  /** `area` is where it was when the pointer was at `grabbed`. */
  | { kind: "move"; start: Point; area: Area; grabbed: Point; pointer: Point };

export function draggedArea(
  drag: Drag,
  bounds: Size,
  ratio: number | null = null,
): Area | null {
  switch (drag.kind) {
    case "hover":
      return null;
    case "resize":
      return areaBetween(drag.start, drag.pointer, bounds, ratio);
    case "move": {
      const { area, grabbed, pointer } = drag;
      const by = { x: pointer.x - grabbed.x, y: pointer.y - grabbed.y };
      return moveArea(area, by, bounds);
    }
  }
}

/** With `keepsSize`, the area moves as a whole. */
export function dragTo(
  drag: Drag,
  to: Point,
  keepsSize: boolean,
  bounds: Size,
  ratio: number | null = null,
): Drag {
  if (drag.kind === "hover") return { kind: "hover", pointer: to };
  if (drag.kind === (keepsSize ? "move" : "resize")) {
    return { ...drag, pointer: to };
  }
  const area = draggedArea(drag, bounds, ratio);
  if (!area) return drag;
  if (drag.kind === "resize") {
    const { start, pointer } = drag;
    return { kind: "move", start, area, grabbed: pointer, pointer: to };
  }
  const start = {
    x: drag.start.x + area.x - drag.area.x,
    y: drag.start.y + area.y - drag.area.y,
  };
  return { kind: "resize", start, pointer: to };
}

/** Moves one edge or corner of the area to a point. */
export function resizeArea(
  area: Area,
  handle: Handle,
  to: Point,
  bounds: Size,
  ratio: number | null = null,
): Area {
  const anchor = {
    x: handle.includes("w") ? area.x + area.width : area.x,
    y: handle.includes("n") ? area.y + area.height : area.y,
  };
  const corner = { ...to };
  if (handle === "e" || handle === "w") {
    const height = ratio ? 0 : area.height;
    corner.y = anchor.y + height;
  }
  if (handle === "n" || handle === "s") {
    const width = ratio ? 0 : area.width;
    corner.x = anchor.x + width;
  }
  return areaBetween(anchor, corner, bounds, ratio);
}

export function moveArea(area: Area, by: Point, bounds: Size): Area {
  return {
    ...area,
    x: clamp(area.x + by.x, 0, bounds.width - area.width),
    y: clamp(area.y + by.y, 0, bounds.height - area.height),
  };
}

/**
 * Gives the area a new size, and moves it only if it would not fit. With
 * `keepRatio`, a size that is too large shrinks as a whole.
 */
export function resizeTo(
  area: Area,
  size: Size,
  bounds: Size,
  keepRatio = false,
): Area {
  const shrink = keepRatio
    ? Math.min(1, bounds.width / size.width, bounds.height / size.height)
    : 1;
  const width = clamp(size.width * shrink, 1, bounds.width);
  const height = clamp(size.height * shrink, 1, bounds.height);
  return moveArea(
    { x: area.x, y: area.y, width, height },
    { x: 0, y: 0 },
    bounds,
  );
}

/** Half as wide or high as `bounds`, in the middle. */
export function centeredArea(bounds: Size, ratio: number | null): Area {
  let width = bounds.width / 2;
  let height = bounds.height / 2;
  if (ratio) {
    width = Math.min(width, height * ratio);
    height = width / ratio;
  }
  return {
    x: (bounds.width - width) / 2,
    y: (bounds.height - height) / 2,
    width,
    height,
  };
}

export function contains(area: Area, point: Point): boolean {
  return (
    point.x >= area.x &&
    point.x < area.x + area.width &&
    point.y >= area.y &&
    point.y < area.y + area.height
  );
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}
