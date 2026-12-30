import {
  HANDLES,
  resizeArea,
  type Area,
  type Handle,
  type Point,
  type Size,
} from "../area.ts";
import type { Annotation } from "./document.ts";
import {
  COUNTERS,
  FONTS,
  HIGHLIGHTERS,
  sizeFrom,
  sizeOf,
  STROKES,
} from "./sizes.ts";
import { coversArea, drawsAndMoves, type EditorTool } from "./tools.ts";

export type HandleName = Handle | "from" | "to" | "bend";

/** The point halfway along an arrow or a line. */
export function middle(line: {
  from: Point;
  to: Point;
  bend: Point | null;
}): Point {
  return (
    line.bend ?? {
      x: (line.from.x + line.to.x) / 2,
      y: (line.from.y + line.to.y) / 2,
    }
  );
}

/** The control point of the curve that passes through `bend`. */
export function controlPoint(from: Point, to: Point, bend: Point): Point {
  return {
    x: 2 * bend.x - (from.x + to.x) / 2,
    y: 2 * bend.y - (from.y + to.y) / 2,
  };
}

/** The points that a stroke passes through. */
function pathOf(annotation: Annotation): Point[] {
  if (annotation.kind === "pencil" || annotation.kind === "highlighter") {
    return annotation.points;
  }
  if (annotation.kind !== "arrow" && annotation.kind !== "line") return [];
  const { from, to, bend } = annotation;
  if (!bend) return [from, to];
  const control = controlPoint(from, to, bend);
  return Array.from({ length: 25 }, (_, index) => {
    const t = index / 24;
    const at = (axis: "x" | "y") =>
      (1 - t) ** 2 * from[axis] +
      2 * (1 - t) * t * control[axis] +
      t ** 2 * to[axis];
    return { x: at("x"), y: at("y") };
  });
}

export function boundsOf(annotation: Annotation, scale: number): Area {
  if ("area" in annotation) return annotation.area;
  if (annotation.kind === "counter") {
    const radius = sizeOf(COUNTERS, annotation.size, scale);
    const { x, y } = annotation.at;
    return {
      x: x - radius,
      y: y - radius,
      width: radius * 2,
      height: radius * 2,
    };
  }
  const path = pathOf(annotation);
  const xs = path.map(({ x }) => x);
  const ys = path.map(({ y }) => y);
  const [left, top] = [Math.min(...xs), Math.min(...ys)];
  return {
    x: left,
    y: top,
    width: Math.max(...xs) - left,
    height: Math.max(...ys) - top,
  };
}

function distanceToSegment(point: Point, a: Point, b: Point): number {
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const length = dx * dx + dy * dy;
  const along = ((point.x - a.x) * dx + (point.y - a.y) * dy) / (length || 1);
  const t = Math.min(Math.max(along, 0), 1);
  return Math.hypot(point.x - a.x - t * dx, point.y - a.y - t * dy);
}

function isInside(area: Area, point: Point, margin: number): boolean {
  return (
    point.x >= area.x - margin &&
    point.y >= area.y - margin &&
    point.x <= area.x + area.width + margin &&
    point.y <= area.y + area.height + margin
  );
}

/** Whether a click at `point` means this annotation. Outlines have a hole. */
export function isHit(
  annotation: Annotation,
  point: Point,
  scale: number,
  tolerance: number,
): boolean {
  const stroke = sizeOf(STROKES, annotation.size, scale) / 2 + tolerance;
  switch (annotation.kind) {
    case "arrow":
    case "line":
    case "pencil":
    case "highlighter": {
      const reach =
        annotation.kind === "highlighter"
          ? sizeOf(HIGHLIGHTERS, annotation.size, scale) / 2 + tolerance
          : stroke;
      const path = pathOf(annotation);
      return path.some(
        (to, index) =>
          distanceToSegment(point, path[Math.max(index - 1, 0)], to) <= reach,
      );
    }
    case "rectangle":
    case "spotlight":
      return (
        isInside(annotation.area, point, stroke) &&
        !isInside(annotation.area, point, -stroke)
      );
    case "ellipse": {
      const { x, y, width, height } = annotation.area;
      const [rx, ry] = [Math.max(width / 2, 1), Math.max(height / 2, 1)];
      const radius = Math.hypot(
        (point.x - x - rx) / rx,
        (point.y - y - ry) / ry,
      );
      return Math.abs(radius - 1) * Math.min(rx, ry) <= stroke;
    }
    default:
      return isInside(boundsOf(annotation, scale), point, tolerance);
  }
}

/** Whether a press on an annotation moves it, instead of using the tool. */
export function isGrabbed(
  annotation: Annotation,
  tool: EditorTool,
  isSelected: boolean,
): boolean {
  if (tool === "select" || tool === "background") return true;
  if (!drawsAndMoves(tool)) return false;
  return isSelected || !coversArea(annotation.kind);
}

/** How far along a side a handle is, from 0 to 1. */
function along(name: Handle, low: string, high: string): number {
  if (name.includes(low)) return 0;
  return name.includes(high) ? 1 : 0.5;
}

export function areaHandles(area: Area): { name: Handle; at: Point }[] {
  return HANDLES.map((name) => ({
    name,
    at: {
      x: area.x + area.width * along(name, "w", "e"),
      y: area.y + area.height * along(name, "n", "s"),
    },
  }));
}

export function handlesOf(
  annotation: Annotation,
  scale: number,
): { name: HandleName; at: Point }[] {
  switch (annotation.kind) {
    case "arrow":
    case "line":
      return [
        { name: "from", at: annotation.from },
        { name: "bend", at: middle(annotation) },
        { name: "to", at: annotation.to },
      ];
    case "text":
    case "counter":
      return areaHandles(boundsOf(annotation, scale)).filter(
        ({ name }) => name.length === 2,
      );
    case "pencil":
    case "highlighter":
      return [];
    default:
      return areaHandles(annotation.area);
  }
}

/** Handles keep this much room around a mark, in points. */
const HANDLE_ROOM = 36;

/**
 * How far a handle moves out from a small mark, in points. Otherwise the
 * handles cover the mark, and a press on it cannot move it. `shown` is the size
 * of the mark on the screen.
 */
export function handleShift(name: HandleName, shown: Size): Point {
  if (name === "from" || name === "to" || name === "bend") {
    return { x: 0, y: 0 };
  }
  const missing = {
    width: Math.max(HANDLE_ROOM - shown.width, 0),
    height: Math.max(HANDLE_ROOM - shown.height, 0),
  };
  return {
    x: (along(name, "w", "e") - 0.5) * missing.width,
    y: (along(name, "n", "s") - 0.5) * missing.height,
  };
}

/** Scales text from the corner opposite to the handle. */
function resizeText(
  annotation: Extract<Annotation, { kind: "text" }>,
  handle: Handle,
  to: Point,
  scale: number,
): Annotation {
  const { area } = annotation;
  const leftwards = handle.includes("w");
  const upwards = handle.includes("n");
  const wanted = {
    width: leftwards ? area.x + area.width - to.x : to.x - area.x,
    height: upwards ? area.y + area.height - to.y : to.y - area.y,
  };
  // The nearest point on the diagonal, so that both directions count.
  const growth =
    (wanted.width * area.width + wanted.height * area.height) /
    (area.width ** 2 + area.height ** 2);
  const font = sizeOf(FONTS, annotation.size, scale);
  const size = sizeFrom(FONTS, font * growth, scale);
  const allowed = sizeOf(FONTS, size, scale) / font;
  const width = area.width * allowed;
  const height = area.height * allowed;
  return {
    ...annotation,
    size,
    area: {
      x: leftwards ? area.x + area.width - width : area.x,
      y: upwards ? area.y + area.height - height : area.y,
      width,
      height,
    },
  };
}

export function moveHandle(
  annotation: Annotation,
  name: HandleName,
  to: Point,
  bounds: Size,
  keepRatio: boolean,
  scale: number,
): Annotation {
  if (annotation.kind === "arrow" || annotation.kind === "line") {
    return { ...annotation, [name]: to };
  }
  if (annotation.kind === "counter") {
    const { x, y } = annotation.at;
    const radius = (Math.abs(to.x - x) + Math.abs(to.y - y)) / 2;
    return { ...annotation, size: sizeFrom(COUNTERS, radius, scale) };
  }
  if (
    !("area" in annotation) ||
    name === "from" ||
    name === "to" ||
    name === "bend"
  ) {
    return annotation;
  }
  if (annotation.kind === "text") {
    return resizeText(annotation, name, to, scale);
  }
  const { width, height } = annotation.area;
  const ratio =
    keepRatio || annotation.kind === "image" ? width / height : null;
  return {
    ...annotation,
    area: resizeArea(annotation.area, name, to, bounds, ratio),
  };
}
