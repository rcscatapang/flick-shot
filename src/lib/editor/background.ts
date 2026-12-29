import type { Area, Size } from "../area.ts";

export type Fill =
  | { kind: "gradient"; name: string }
  | { kind: "color"; color: string }
  /** `from` is the path of the file, or `desktop`. */
  | { kind: "image"; source: string; from: string };

/** Lengths are points. */
export interface Background {
  fill: Fill;
  padding: number;
  radius: number;
  /** From 0 to 100. */
  shadow: number;
  /** Where the image goes when there is more room: 0, 0.5, or 1. */
  align: { x: number; y: number };
  /** Width divided by height, or `null` to follow the image. */
  ratio: number | null;
  /** Whether the space around the content was evened out. */
  balance: boolean;
}

/** A preset names its image, and the image loads when the preset is used. */
export interface Preset {
  name: string;
  background: Omit<Background, "fill"> & {
    fill: Exclude<Fill, { kind: "image" }> | { kind: "image"; from: string };
  };
}

export const DESKTOP = "desktop";
export const MAX_PADDING = 200;
export const MAX_RADIUS = 48;
/** WebKit draws nothing on a canvas with more pixels. */
export const MAX_PIXELS = 268_435_456;
export const RATIOS = {
  "1:1": 1,
  "4:3": 4 / 3,
  "3:2": 3 / 2,
  "16:9": 16 / 9,
  "9:16": 9 / 16,
};

export const DEFAULT_BACKGROUND: Background = {
  fill: { kind: "gradient", name: "Dusk" },
  padding: 64,
  radius: 12,
  shadow: 50,
  align: { x: 0.5, y: 0.5 },
  ratio: null,
  balance: false,
};

/** The angle is in degrees, clockwise from a gradient that goes up. */
export const GRADIENTS: { name: string; angle: number; colors: string[] }[] = [
  { name: "Dusk", angle: 135, colors: ["#5b6cff", "#b06ab3", "#ffb38a"] },
  { name: "Lagoon", angle: 150, colors: ["#0fb8ad", "#1fc8db", "#2cb5e8"] },
  { name: "Ember", angle: 120, colors: ["#ff512f", "#f09819"] },
  { name: "Orchid", angle: 140, colors: ["#da4ea2", "#7f53ac", "#647dee"] },
  { name: "Meadow", angle: 160, colors: ["#a8e063", "#56ab2f"] },
  { name: "Glacier", angle: 180, colors: ["#e0f3ff", "#a6c8ff", "#7ea6f4"] },
  { name: "Peach", angle: 135, colors: ["#ffecd2", "#fcb69f"] },
  { name: "Midnight", angle: 160, colors: ["#0f2027", "#203a43", "#2c5364"] },
  { name: "Coral", angle: 130, colors: ["#ff9a9e", "#fecfef"] },
  { name: "Harbor", angle: 145, colors: ["#1e3c72", "#2a5298", "#5b86e5"] },
  { name: "Citrus", angle: 125, colors: ["#fdfc47", "#24fe41"] },
  { name: "Plum", angle: 150, colors: ["#41295a", "#2f0743"] },
  { name: "Sand", angle: 160, colors: ["#f3e7d3", "#d9c3a0"] },
  { name: "Mint", angle: 135, colors: ["#d4fc79", "#96e6a1"] },
  { name: "Berry", angle: 140, colors: ["#8e2de2", "#4a00e0"] },
  { name: "Sunrise", angle: 180, colors: ["#355c7d", "#c06c84", "#f8b195"] },
  { name: "Slate", angle: 160, colors: ["#4b6075", "#28313b"] },
  { name: "Rose", angle: 130, colors: ["#f857a6", "#ff5858"] },
  { name: "Fog", angle: 180, colors: ["#fdfbfb", "#dfe4ea"] },
  { name: "Aurora", angle: 135, colors: ["#00c9a7", "#3a7bd5", "#845ec2"] },
];

/** The size of the result, and the area of the image in it. In pixels. */
export interface Frame extends Size {
  image: Area;
  radius: number;
}

/** `scale` is pixels per point. */
export function frameOf(
  visible: Size,
  background: Background | null,
  scale: number,
): Frame {
  if (!background) {
    const { width, height } = visible;
    return { width, height, image: { x: 0, y: 0, width, height }, radius: 0 };
  }
  const { ratio, align } = background;
  const padding = Math.round(background.padding * scale);
  let width = visible.width + 2 * padding;
  let height = visible.height + 2 * padding;
  if (ratio && width / height < ratio) width = Math.round(height * ratio);
  else if (ratio) height = Math.round(width / ratio);
  const image = {
    x: padding + Math.round((width - visible.width - 2 * padding) * align.x),
    y: padding + Math.round((height - visible.height - 2 * padding) * align.y),
    width: visible.width,
    height: visible.height,
  };
  // A larger radius than half a side would change the shape.
  const most = Math.min(visible.width, visible.height) / 2;
  return {
    width,
    height,
    image,
    radius: Math.min(background.radius * scale, most),
  };
}

export function isTooLarge({ width, height }: Size): boolean {
  return width * height > MAX_PIXELS;
}

/** How different a color can be and still count as the same, out of 255. */
const TOLERANCE = 8;

/**
 * The part of the image that leaves the same space on each side of the content.
 * The space is where rows or columns have only the color of the first pixel. A
 * side that the content touches stays as it is.
 */
export function balancedArea(
  pixels: Uint8ClampedArray,
  { width, height }: Size,
): Area {
  const whole = { x: 0, y: 0, width, height };
  const isEmpty = (x: number, y: number) => {
    const index = (y * width + x) * 4;
    return [0, 1, 2, 3].every(
      (part) => Math.abs(pixels[index + part] - pixels[part]) <= TOLERANCE,
    );
  };
  const rowIsEmpty = (y: number) => {
    for (let x = 0; x < width; x++) if (!isEmpty(x, y)) return false;
    return true;
  };
  const columnIsEmpty = (x: number) => {
    for (let y = 0; y < height; y++) if (!isEmpty(x, y)) return false;
    return true;
  };
  let top = 0;
  while (top < height && rowIsEmpty(top)) top++;
  if (top === height) return whole;
  let bottom = 0;
  while (rowIsEmpty(height - 1 - bottom)) bottom++;
  let left = 0;
  while (columnIsEmpty(left)) left++;
  let right = 0;
  while (columnIsEmpty(width - 1 - right)) right++;

  const spaces = [left, top, right, bottom].filter((space) => space > 0);
  if (spaces.length === 0) return whole;
  const even = Math.min(...spaces);
  const cut = (space: number) => Math.max(space - even, 0);
  return {
    x: cut(left),
    y: cut(top),
    width: width - cut(left) - cut(right),
    height: height - cut(top) - cut(bottom),
  };
}
