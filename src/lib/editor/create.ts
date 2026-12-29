import { areaBetween, type Point } from "@/lib/area";
import { nextId, type Annotation, type Document } from "@/lib/editor/document";
import type { EditorTool, Look } from "@/lib/editor/tools";

/** The annotation that a press at `at` starts, or `null` if the tool draws none. */
export function startAnnotation(
  tool: EditorTool,
  at: Point,
  look: Look,
  document: Document,
): Annotation | null {
  const common = { id: nextId(document), color: look.color, size: look.size };
  const area = { ...at, width: 0, height: 0 };
  switch (tool) {
    case "arrow":
    case "line":
      return { ...common, kind: tool, from: at, to: at, bend: null };
    case "rectangle":
    case "filled":
    case "ellipse":
    case "spotlight":
      return { ...common, kind: tool, area };
    case "pencil":
    case "highlighter":
      return { ...common, kind: tool, points: [at] };
    case "counter":
      return { ...common, kind: tool, at };
    case "redaction": {
      const seed = crypto.getRandomValues(new Uint32Array(1))[0];
      return { ...common, kind: tool, area, method: look.method, seed };
    }
    default:
      return null;
  }
}

/** The new annotation after the pointer moved to `to`. Shift keeps it regular. */
export function dragAnnotation(
  annotation: Annotation,
  start: Point,
  to: Point,
  document: Document,
  regular: boolean,
): Annotation {
  switch (annotation.kind) {
    case "arrow":
    case "line":
      return { ...annotation, to: regular ? snapAngle(start, to) : to };
    case "pencil":
    case "highlighter":
      return {
        ...annotation,
        points: regular
          ? [start, snapAngle(start, to)]
          : [...annotation.points, to],
      };
    case "counter":
      return { ...annotation, at: to };
    case "text":
    case "image":
      return annotation;
    default:
      return {
        ...annotation,
        area: areaBetween(start, to, document.size, regular ? 1 : null),
      };
  }
}

/** Turns the line to the nearest multiple of 45 degrees. */
function snapAngle(from: Point, to: Point): Point {
  const step = Math.PI / 4;
  const angle =
    Math.round(Math.atan2(to.y - from.y, to.x - from.x) / step) * step;
  const length = Math.hypot(to.x - from.x, to.y - from.y);
  return {
    x: from.x + Math.cos(angle) * length,
    y: from.y + Math.sin(angle) * length,
  };
}

/** Whether a drag was long enough to mean something. */
export function isWorthKeeping(
  annotation: Annotation,
  smallest: number,
): boolean {
  if ("area" in annotation) {
    return (
      annotation.area.width >= smallest && annotation.area.height >= smallest
    );
  }
  if (annotation.kind === "arrow" || annotation.kind === "line") {
    const { from, to } = annotation;
    return Math.hypot(to.x - from.x, to.y - from.y) >= smallest;
  }
  return true;
}
