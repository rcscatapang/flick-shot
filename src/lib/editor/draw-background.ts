import type { Area, Size } from "@/lib/area";
import {
  balancedArea,
  DEFAULT_BACKGROUND,
  DESKTOP,
  frameOf,
  GRADIENTS,
  isTooLarge,
  type Background,
  type Fill,
  type Preset,
} from "@/lib/editor/background";
import { visibleArea, type Document } from "@/lib/editor/document";
import { createCanvas, drawTurned } from "@/lib/editor/draw";
import { loadedImage, loadImage, readAsDataUrl } from "@/lib/editor/images";
import { invoke } from "@tauri-apps/api/core";

/**
 * Draws the background and the shadow of the image, but not the image. The
 * picture that goes on top can hide things that the image still shows.
 */
export function drawBackground(
  context: CanvasRenderingContext2D,
  document: Document,
  image: HTMLImageElement,
  scale: number,
) {
  const { background } = document;
  if (!background) return;
  const visible = visibleArea(document);
  const frame = frameOf(visible, background, scale);
  drawFill(context, background.fill, frame);
  if (background.shadow === 0) return;

  const shape = createCanvas(visible);
  shape.beginPath();
  shape.roundRect(0, 0, visible.width, visible.height, frame.radius);
  shape.clip();
  shape.translate(-visible.x, -visible.y);
  const whole = { x: 0, y: 0, ...document.size };
  drawTurned(shape, image, whole, document.orientation);

  const strength = background.shadow / 100;
  // A shadow ignores the zoom of the context, so its lengths are multiplied.
  const zoom = context.getTransform().a;
  // The image itself lands outside the canvas, and only the shadow is visible.
  const away = frame.width + visible.width;
  context.save();
  context.shadowColor = `rgb(0 0 0 / ${0.2 + strength * 0.4})`;
  context.shadowBlur = (10 + strength * 50) * scale * zoom;
  context.shadowOffsetX = away * zoom;
  context.shadowOffsetY = (4 + strength * 20) * scale * zoom;
  context.drawImage(shape.canvas, frame.image.x - away, frame.image.y);
  context.restore();
}

function drawFill(context: CanvasRenderingContext2D, fill: Fill, size: Size) {
  const { width, height } = size;
  switch (fill.kind) {
    case "color":
      context.fillStyle = fill.color;
      break;
    case "gradient": {
      const gradient =
        GRADIENTS.find(({ name }) => name === fill.name) ?? GRADIENTS[0];
      const angle = (gradient.angle * Math.PI) / 180;
      const [dx, dy] = [Math.sin(angle), -Math.cos(angle)];
      const reach = (Math.abs(dx) * width + Math.abs(dy) * height) / 2;
      const line = context.createLinearGradient(
        width / 2 - dx * reach,
        height / 2 - dy * reach,
        width / 2 + dx * reach,
        height / 2 + dy * reach,
      );
      gradient.colors.forEach((color, index, all) =>
        line.addColorStop(index / (all.length - 1), color),
      );
      context.fillStyle = line;
      break;
    }
    case "image": {
      const picture = loadedImage(fill.source);
      if (picture) drawCover(context, picture, size);
      return;
    }
  }
  context.fillRect(0, 0, width, height);
}

/** Fills the whole size and cuts off what does not fit. */
function drawCover(
  context: CanvasRenderingContext2D,
  picture: HTMLImageElement,
  { width, height }: Size,
) {
  const { naturalWidth, naturalHeight } = picture;
  const zoom = Math.max(width / naturalWidth, height / naturalHeight);
  const [cutWidth, cutHeight] = [width / zoom, height / zoom];
  context.imageSmoothingQuality = "high";
  context.drawImage(
    picture,
    (naturalWidth - cutWidth) / 2,
    (naturalHeight - cutHeight) / 2,
    cutWidth,
    cutHeight,
    0,
    0,
    width,
    height,
  );
}

/**
 * The pixels of the background and the shadow, at the full size of the export.
 * Making a PNG of them would stop the page for up to a second.
 */
export function drawBackdrop(
  document: Document,
  image: HTMLImageElement,
  scale: number,
): ImageData {
  const frame = frameOf(visibleArea(document), document.background, scale);
  if (isTooLarge(frame)) {
    throw new Error(
      "The background is too large for this capture. Choose another ratio or less padding.",
    );
  }
  const context = createCanvas(frame);
  drawBackground(context, document, image, scale);
  return context.getImageData(0, 0, frame.width, frame.height);
}

/** The crop that evens out the space around the content that is visible. */
export function balancedCrop(
  document: Document,
  image: HTMLImageElement,
): Area {
  const visible = visibleArea(document);
  const context = createCanvas(visible, true);
  context.translate(-visible.x, -visible.y);
  const whole = { x: 0, y: 0, ...document.size };
  drawTurned(context, image, whole, document.orientation);
  const { width, height } = visible;
  const { data } = context.getImageData(0, 0, width, height);
  const balanced = balancedArea(data, visible);
  return {
    ...balanced,
    x: balanced.x + visible.x,
    y: balanced.y + visible.y,
  };
}

/** Loads the desktop picture or a file, so that drawing can use it. */
export async function loadFill(from: string): Promise<Fill> {
  const bytes = await invoke<ArrayBuffer>("background_image", {
    path: from === DESKTOP ? null : from,
  });
  const source = await readAsDataUrl(new Blob([bytes], { type: "image/jpeg" }));
  await loadImage(source);
  return { kind: "image", source, from };
}

/** A preset without its image still works. It gets a plain gradient instead. */
export async function applyPreset(
  document: Document,
  { background }: Preset,
  image: HTMLImageElement,
): Promise<{ document: Document; problem: string | null }> {
  let fill: Fill;
  let problem: string | null = null;
  if (background.fill.kind === "image") {
    try {
      fill = await loadFill(background.fill.from);
    } catch (reason) {
      fill = DEFAULT_BACKGROUND.fill;
      problem = String(reason);
    }
  } else {
    fill = background.fill;
  }
  const crop = background.balance
    ? balancedCrop(document, image)
    : document.crop;
  return {
    document: { ...document, crop, background: { ...background, fill } },
    problem,
  };
}

export function presetOf(name: string, background: Background): Preset {
  const { fill } = background;
  return {
    name,
    background: {
      ...background,
      fill: fill.kind === "image" ? { kind: "image", from: fill.from } : fill,
    },
  };
}
