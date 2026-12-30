import type { Area, Point, Size } from "../area.ts";
import type { Background } from "./background.ts";

/** The image is mirrored first if `flipped`, then turned clockwise. */
export interface Orientation {
  turns: number;
  flipped: boolean;
}

export type TextStyle = "plain" | "outlined" | "label";
export type RedactionMethod = "solid" | "pixelate" | "blur";

interface Common {
  id: number;
  color: string;
  /**
   * From 1 to 5, also between two steps. `sizes.ts` holds what it means for each
   * kind.
   */
  size: number;
}

/** Positions are pixels of the whole image, after its orientation. */
export type Annotation = Common &
  (
    | { kind: "arrow" | "line"; from: Point; to: Point; bend: Point | null }
    | {
        kind: "rectangle" | "filled" | "ellipse" | "spotlight";
        area: Area;
      }
    | { kind: "pencil" | "highlighter"; points: Point[] }
    | { kind: "text"; area: Area; text: string; style: TextStyle }
    /** Counters show their place among the counters. */
    | { kind: "counter"; at: Point }
    | { kind: "image"; area: Area; source: string; orientation: Orientation }
    | {
        kind: "redaction";
        area: Area;
        method: RedactionMethod;
        /** Starts the random values, so that every drawing looks the same. */
        seed: number;
      }
  );

export type Kind = Annotation["kind"];

export interface Document {
  version: 1;
  /** The whole image after its orientation. */
  size: Size;
  orientation: Orientation;
  crop: Area | null;
  background: Background | null;
  /** Pixels of the export for each pixel of the image. */
  outputScale: number;
  /** From bottom to top. */
  annotations: Annotation[];
}

export function createDocument(size: Size): Document {
  return {
    version: 1,
    size,
    orientation: { turns: 0, flipped: false },
    crop: null,
    background: null,
    outputScale: 1,
    annotations: [],
  };
}

export function visibleArea(document: Document): Area {
  return document.crop ?? { x: 0, y: 0, ...document.size };
}

/** The whole pixels that an area touches, inside `bounds`. */
export function wholePixels(area: Area, bounds: Area): Area {
  const left = Math.max(Math.floor(area.x), bounds.x);
  const top = Math.max(Math.floor(area.y), bounds.y);
  const right = Math.min(
    Math.ceil(area.x + area.width),
    bounds.x + bounds.width,
  );
  const bottom = Math.min(
    Math.ceil(area.y + area.height),
    bounds.y + bounds.height,
  );
  return {
    x: left,
    y: top,
    width: Math.max(right - left, 0),
    height: Math.max(bottom - top, 0),
  };
}

/**
 * Whether the original holds something that a redaction hides. A redaction
 * outside of the crop counts too, because the original has that part.
 */
export function hasRedactions(document: Document): boolean {
  return document.annotations.some(({ kind }) => kind === "redaction");
}

/** The redacted pixels, counted from the corner of the export. */
export function redactedAreas(document: Document): Area[] {
  const visible = visibleArea(document);
  return document.annotations
    .filter((annotation) => annotation.kind === "redaction")
    .map(({ area }) => wholePixels(area, visible))
    .filter((area) => area.width > 0 && area.height > 0)
    .map((area) => ({ ...area, x: area.x - visible.x, y: area.y - visible.y }));
}

export function counterNumber(document: Document, id: number): number {
  const counters = document.annotations.filter(
    ({ kind }) => kind === "counter",
  );
  return counters.findIndex((counter) => counter.id === id) + 1;
}

type Move = (point: Point) => Point;

/** The area between the new places of two corners. */
function mapArea(area: Area, move: Move): Area {
  const a = move(area);
  const b = move({ x: area.x + area.width, y: area.y + area.height });
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(a.x - b.x),
    height: Math.abs(a.y - b.y),
  };
}

export function moveAnnotation(annotation: Annotation, move: Move): Annotation {
  switch (annotation.kind) {
    case "arrow":
    case "line":
      return {
        ...annotation,
        from: move(annotation.from),
        to: move(annotation.to),
        bend: annotation.bend && move(annotation.bend),
      };
    case "pencil":
    case "highlighter":
      return { ...annotation, points: annotation.points.map(move) };
    case "counter":
      return { ...annotation, at: move(annotation.at) };
    case "text": {
      // Text stays upright, so only its center moves.
      const { x, y, width, height } = annotation.area;
      const center = move({ x: x + width / 2, y: y + height / 2 });
      const area = {
        x: center.x - width / 2,
        y: center.y - height / 2,
        width,
        height,
      };
      return { ...annotation, area };
    }
    default:
      return { ...annotation, area: mapArea(annotation.area, move) };
  }
}

function reorient(
  document: Document,
  size: Size,
  move: Move,
  change: (orientation: Orientation) => Orientation,
): Document {
  const annotations: Annotation[] = [];
  for (const annotation of document.annotations) {
    const moved = moveAnnotation(annotation, move);
    if (moved.kind === "image") moved.orientation = change(moved.orientation);
    annotations.push(moved);
  }
  return {
    ...document,
    size,
    orientation: change(document.orientation),
    crop: document.crop && mapArea(document.crop, move),
    annotations,
  };
}

export function rotate(document: Document): Document {
  const { width, height } = document.size;
  return reorient(
    document,
    { width: height, height: width },
    ({ x, y }) => ({ x: height - y, y: x }),
    ({ turns, flipped }) => ({ turns: (turns + 1) % 4, flipped }),
  );
}

/** Mirrors left and right. */
export function flip(document: Document): Document {
  const { width } = document.size;
  return reorient(
    document,
    document.size,
    ({ x, y }) => ({ x: width - x, y }),
    // A mirror after a turn is the same as the opposite turn after a mirror.
    ({ turns, flipped }) => ({ turns: (4 - turns) % 4, flipped: !flipped }),
  );
}

export function replaceAnnotation(
  document: Document,
  annotation: Annotation,
): Document {
  return {
    ...document,
    annotations: document.annotations.map((other) =>
      other.id === annotation.id ? annotation : other,
    ),
  };
}

export function removeAnnotation(document: Document, id: number): Document {
  return {
    ...document,
    annotations: document.annotations.filter((other) => other.id !== id),
  };
}

export function addAnnotation(
  document: Document,
  annotation: Annotation,
): Document {
  return { ...document, annotations: [...document.annotations, annotation] };
}

export function nextId(document: Document): number {
  return Math.max(0, ...document.annotations.map(({ id }) => id)) + 1;
}
