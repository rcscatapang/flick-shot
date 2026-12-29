import type { Area, Point, Size } from "@/lib/area";
import {
  counterNumber,
  visibleArea,
  wholePixels,
  type Annotation,
  type Document,
  type Orientation,
} from "@/lib/editor/document";
import { controlPoint } from "@/lib/editor/geometry";
import { loadedImage } from "@/lib/editor/images";
import { mixBlocks } from "@/lib/editor/redaction";
import {
  BLOCKS,
  COUNTERS,
  FONTS,
  HIGHLIGHTERS,
  sizeOf,
  STROKES,
} from "@/lib/editor/sizes";
import { contrastOf, fontOf, LINE_HEIGHT, paddingOf } from "@/lib/editor/text";

type Context = CanvasRenderingContext2D;
type Of<K extends Annotation["kind"]> = Extract<Annotation, { kind: K }>;

/** Draws the image into `area`, mirrored and turned. */
export function drawTurned(
  context: Context,
  image: CanvasImageSource,
  area: Area,
  { turns, flipped }: Orientation,
) {
  const sideways = turns % 2 === 1;
  const width = sideways ? area.height : area.width;
  const height = sideways ? area.width : area.height;
  context.save();
  context.translate(area.x + area.width / 2, area.y + area.height / 2);
  context.rotate((turns * Math.PI) / 2);
  if (flipped) context.scale(-1, 1);
  context.drawImage(image, -width / 2, -height / 2, width, height);
  context.restore();
}

/**
 * Draws everything above the image. The preview and the export both use this,
 * so they look the same. `scale` is pixels per point.
 */
export function drawAnnotations(
  context: Context,
  document: Document,
  image: HTMLImageElement,
  scale: number,
) {
  drawSpotlights(context, document, scale);
  for (const annotation of document.annotations) {
    context.save();
    context.strokeStyle = annotation.color;
    context.fillStyle = annotation.color;
    context.lineWidth = sizeOf(STROKES, annotation.size, scale);
    context.lineCap = "round";
    context.lineJoin = "round";
    drawAnnotation(context, annotation, document, image, scale);
    context.restore();
  }
}

function drawAnnotation(
  context: Context,
  annotation: Annotation,
  document: Document,
  image: HTMLImageElement,
  scale: number,
) {
  switch (annotation.kind) {
    case "arrow":
    case "line":
      return drawLine(context, annotation);
    case "rectangle":
      return outline(context, annotation.area, scale);
    case "filled": {
      const { x, y, width, height } = annotation.area;
      return context.fillRect(x, y, width, height);
    }
    case "ellipse": {
      const { x, y, width, height } = annotation.area;
      const [rx, ry] = [width / 2, height / 2];
      context.beginPath();
      context.ellipse(x + rx, y + ry, rx, ry, 0, 0, Math.PI * 2);
      return context.stroke();
    }
    case "pencil":
      return drawPath(context, annotation.points);
    case "highlighter":
      context.globalAlpha = 0.4;
      context.lineWidth = sizeOf(HIGHLIGHTERS, annotation.size, scale);
      context.lineCap = "butt";
      return drawPath(context, annotation.points);
    case "text":
      return drawText(context, annotation, scale);
    case "counter":
      return drawCounter(
        context,
        annotation,
        counterNumber(document, annotation.id),
        scale,
      );
    case "image": {
      const dropped = loadedImage(annotation.source);
      if (dropped) {
        drawTurned(context, dropped, annotation.area, annotation.orientation);
      }
      return;
    }
    case "redaction":
      return drawRedaction(context, annotation, document, image, scale);
    case "spotlight":
      return;
  }
}

function outline(context: Context, area: Area, scale: number) {
  context.beginPath();
  context.roundRect(area.x, area.y, area.width, area.height, 3 * scale);
  context.stroke();
}

function drawPath(context: Context, points: Point[]) {
  context.beginPath();
  points.forEach(({ x, y }, index) => {
    if (index === 0) context.moveTo(x, y);
    else context.lineTo(x, y);
  });
  // A click without a move still leaves a dot.
  if (points.length === 1) context.lineTo(points[0].x + 0.01, points[0].y);
  context.stroke();
}

function drawLine(
  context: Context,
  { kind, from, to, bend }: Of<"arrow" | "line">,
) {
  const control = bend && controlPoint(from, to, bend);
  const before = control ?? from;
  const length = Math.hypot(to.x - before.x, to.y - before.y);
  let end = to;
  if (kind === "arrow" && length > 0) {
    const forward = {
      x: (to.x - before.x) / length,
      y: (to.y - before.y) / length,
    };
    const head = Math.min(context.lineWidth * 4.5, length);
    const side = head * 0.42;
    // The shaft ends inside the head, so that the tip stays sharp.
    end = {
      x: to.x - forward.x * head * 0.8,
      y: to.y - forward.y * head * 0.8,
    };
    const back = { x: to.x - forward.x * head, y: to.y - forward.y * head };
    context.beginPath();
    context.moveTo(to.x, to.y);
    context.lineTo(back.x - forward.y * side, back.y + forward.x * side);
    context.lineTo(back.x + forward.y * side, back.y - forward.x * side);
    context.closePath();
    context.fill();
  }
  context.beginPath();
  context.moveTo(from.x, from.y);
  if (control) context.quadraticCurveTo(control.x, control.y, end.x, end.y);
  else context.lineTo(end.x, end.y);
  context.stroke();
}

function drawText(
  context: Context,
  { area, text, style, size, color }: Of<"text">,
  scale: number,
) {
  const font = sizeOf(FONTS, size, scale);
  const padding = font * paddingOf(style);
  context.font = fontOf(font);
  context.textBaseline = "middle";
  if (style === "label") {
    context.beginPath();
    context.roundRect(area.x, area.y, area.width, area.height, font * 0.3);
    context.fill();
    context.fillStyle = contrastOf(color);
  }
  text.split("\n").forEach((line, index) => {
    const x = area.x + padding;
    const y = area.y + padding + (index + 0.5) * font * LINE_HEIGHT;
    if (style === "outlined") {
      context.strokeStyle = contrastOf(color);
      context.lineWidth = font * 0.2;
      context.strokeText(line, x, y);
    }
    context.fillText(line, x, y);
  });
}

function drawCounter(
  context: Context,
  { at, size, color }: Of<"counter">,
  number: number,
  scale: number,
) {
  const radius = sizeOf(COUNTERS, size, scale);
  context.beginPath();
  context.arc(at.x, at.y, radius, 0, Math.PI * 2);
  context.fill();
  context.font = fontOf(radius * (number > 99 ? 0.8 : 1.15));
  context.textAlign = "center";
  context.textBaseline = "middle";
  context.fillStyle = contrastOf(color);
  context.fillText(String(number), at.x, at.y + radius * 0.05);
}

/** Darkens the image outside all spotlights together. */
function drawSpotlights(context: Context, document: Document, scale: number) {
  const areas = document.annotations.flatMap((annotation) =>
    annotation.kind === "spotlight" ? [annotation.area] : [],
  );
  if (areas.length === 0) return;
  const { width, height } = document.size;
  const dark = createCanvas({
    width: context.canvas.width,
    height: context.canvas.height,
  });
  dark.setTransform(context.getTransform());
  dark.fillStyle = "rgb(0 0 0 / 0.55)";
  dark.fillRect(0, 0, width, height);
  dark.globalCompositeOperation = "destination-out";
  dark.fillStyle = "#000000";
  for (const area of areas) {
    dark.beginPath();
    dark.roundRect(area.x, area.y, area.width, area.height, 6 * scale);
    dark.fill();
  }
  context.save();
  context.resetTransform();
  context.drawImage(dark.canvas, 0, 0);
  context.restore();
}

/** Covers whole pixels with opaque colors, so nothing below shows through. */
function drawRedaction(
  context: Context,
  annotation: Of<"redaction">,
  document: Document,
  image: HTMLImageElement,
  scale: number,
) {
  const whole = { x: 0, y: 0, ...document.size };
  const area = wholePixels(annotation.area, whole);
  const { x, y, width, height } = area;
  if (width === 0 || height === 0) return;
  if (annotation.method === "solid") {
    return context.fillRect(x, y, width, height);
  }
  const blocks = blocksOf(annotation, area, document, image, scale);
  // Smooth edges can let a little through, so there is a solid color below.
  context.fillStyle = "#808080";
  context.fillRect(x, y, width, height);
  context.imageSmoothingEnabled = annotation.method === "blur";
  context.imageSmoothingQuality = "high";
  context.drawImage(blocks, x, y, width, height);
}

const knownBlocks = new Map<string, HTMLCanvasElement>();
/**
 * More redactions than anyone draws. With more, each drawing would mix all of
 * them again.
 */
const MAX_KNOWN_BLOCKS = 500;

/** One pixel for each block. The last results are kept, because reading the
 * image for every drawing would be slow. */
function blocksOf(
  { size, seed }: Of<"redaction">,
  area: Area,
  document: Document,
  image: HTMLImageElement,
  scale: number,
): HTMLCanvasElement {
  const key = JSON.stringify([
    image.src,
    document.orientation,
    area,
    size,
    seed,
  ]);
  const known = knownBlocks.get(key);
  if (known) return known;
  const source = createCanvas(area, true);
  source.translate(-area.x, -area.y);
  drawTurned(
    source,
    image,
    { x: 0, y: 0, ...document.size },
    document.orientation,
  );
  const { data } = source.getImageData(0, 0, area.width, area.height);
  const block = Math.round(sizeOf(BLOCKS, size, scale));
  const mixed = mixBlocks(data, area.width, area.height, block, seed);
  const result = createCanvas({ width: mixed.columns, height: mixed.rows });
  result.putImageData(
    new ImageData(mixed.blocks, mixed.columns, mixed.rows),
    0,
    0,
  );
  if (knownBlocks.size > MAX_KNOWN_BLOCKS) knownBlocks.clear();
  knownBlocks.set(key, result.canvas);
  return result.canvas;
}

export function createCanvas(
  { width, height }: Size,
  willReadFrequently = false,
): Context {
  const canvas = window.document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d", { willReadFrequently });
  if (!context) throw new Error("There is not enough memory to draw.");
  return context;
}

/** The annotations alone, at the full size of the export, as PNG. */
export function drawOverlay(
  document: Document,
  image: HTMLImageElement,
  scale: number,
): Promise<Blob> {
  const visible = visibleArea(document);
  const context = createCanvas(visible);
  context.translate(-visible.x, -visible.y);
  drawAnnotations(context, document, image, scale);
  return toPng(context);
}

async function toPng({ canvas }: Context): Promise<Blob> {
  const png = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/png"),
  );
  if (!png) throw new Error("There is not enough memory to export.");
  return png;
}
