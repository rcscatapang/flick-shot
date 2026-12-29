import type { Area, Point, Size } from "../area.ts";
import { MAX_PADDING, MAX_RADIUS, type Background } from "./background.ts";
import type { Annotation, Document, Orientation } from "./document.ts";

/**
 * Reads a saved document. A Flick file can come from someone else, so every
 * value that drawing relies on is checked. Throws if one is wrong.
 */
export function parseDocument(json: string, image: Size): Document {
  const document = JSON.parse(json) as Document;
  const sideways = isOrientation(document.orientation)
    ? document.orientation.turns % 2 === 1
    : false;
  const isValid =
    document.version === 1 &&
    isOrientation(document.orientation) &&
    document.size?.width === (sideways ? image.height : image.width) &&
    document.size.height === (sideways ? image.width : image.height) &&
    (document.crop === null || isCrop(document.crop, document.size)) &&
    (document.background === null || isBackground(document.background)) &&
    isNumber(document.outputScale) &&
    document.outputScale > 0 &&
    Array.isArray(document.annotations) &&
    document.annotations.every(isAnnotation);
  if (!isValid) throw new Error("The annotations of this capture are damaged.");
  return document;
}

function isNumber(value: unknown): value is number {
  return Number.isFinite(value);
}

function isPoint(value: Point): boolean {
  return isNumber(value?.x) && isNumber(value.y);
}

function isArea(value: Area): boolean {
  return (
    isPoint(value) &&
    isWithin(value.width, 0, Number.MAX_VALUE) &&
    isWithin(value.height, 0, Number.MAX_VALUE)
  );
}

function isCrop(crop: Area, size: Size): boolean {
  return (
    isArea(crop) &&
    [crop.x, crop.y, crop.width, crop.height].every(Number.isInteger) &&
    crop.x >= 0 &&
    crop.y >= 0 &&
    crop.width > 0 &&
    crop.height > 0 &&
    crop.x + crop.width <= size.width &&
    crop.y + crop.height <= size.height
  );
}

function isOrientation(value: Orientation): boolean {
  return (
    [0, 1, 2, 3].includes(value?.turns) && typeof value.flipped === "boolean"
  );
}

function isWithin(value: number, low: number, high: number): boolean {
  return isNumber(value) && value >= low && value <= high;
}

function isColor(color: string): boolean {
  return /^#[0-9a-f]{6}$/.test(color);
}

function isBackground(background: Background): boolean {
  const { fill, align, ratio, padding, radius, shadow } = background;
  const isFill =
    fill?.kind === "gradient" ||
    (fill?.kind === "color" && isColor(fill.color)) ||
    (fill?.kind === "image" && fill.source?.startsWith("data:image/"));
  return (
    isFill &&
    isWithin(padding, 0, MAX_PADDING) &&
    isWithin(radius, 0, MAX_RADIUS) &&
    isWithin(shadow, 0, 100) &&
    isWithin(align?.x, 0, 1) &&
    isWithin(align.y, 0, 1) &&
    (ratio === null || isWithin(ratio, 0.1, 10))
  );
}

function isAnnotation(annotation: Annotation): boolean {
  const { id, color, size } = annotation;
  if (!Number.isInteger(id) || !isColor(color)) return false;
  if (![1, 2, 3, 4, 5].includes(size)) return false;
  switch (annotation.kind) {
    case "arrow":
    case "line": {
      const { from, to, bend } = annotation;
      return isPoint(from) && isPoint(to) && (bend === null || isPoint(bend));
    }
    case "rectangle":
    case "filled":
    case "ellipse":
    case "spotlight":
      return isArea(annotation.area);
    case "pencil":
    case "highlighter":
      return annotation.points?.length > 0 && annotation.points.every(isPoint);
    case "text":
      return isArea(annotation.area) && typeof annotation.text === "string";
    case "counter":
      return isPoint(annotation.at);
    case "image":
      return (
        isArea(annotation.area) &&
        isOrientation(annotation.orientation) &&
        annotation.source?.startsWith("data:image/")
      );
    case "redaction":
      return isArea(annotation.area) && isNumber(annotation.seed);
    default:
      return false;
  }
}
