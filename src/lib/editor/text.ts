import type { Size } from "@/lib/area";
import type { TextStyle } from "@/lib/editor/document";
import { FONTS, sizeOf } from "@/lib/editor/sizes";

export const LINE_HEIGHT = 1.25;

export interface TextLook {
  style: TextStyle;
  /** From 1 to 5. */
  size: number;
}

export function fontOf(pixels: number): string {
  return `600 ${pixels}px system-ui, -apple-system, sans-serif`;
}

/** The space between text and the edge of its area, in font sizes. */
export function paddingOf(style: TextStyle): number {
  return style === "label" ? 0.4 : 0.1;
}

const context = document.createElement("canvas").getContext("2d");

/** The area that the text needs, in pixels. `scale` is pixels per point. */
export function measureText(text: string, look: TextLook, scale: number): Size {
  const font = sizeOf(FONTS, look.size, scale);
  const lines = text.split("\n");
  if (!context) throw new Error("There is not enough memory to draw.");
  context.font = fontOf(font);
  const widths = lines.map((line) => context.measureText(line).width);
  const padding = 2 * font * paddingOf(look.style);
  return {
    width: Math.ceil(Math.max(...widths) + padding),
    height: Math.ceil(lines.length * font * LINE_HEIGHT + padding),
  };
}

/** Black or white, whichever is easier to read on `color`. */
export function contrastOf(color: string): string {
  const value = Number.parseInt(color.slice(1), 16);
  const [red, green, blue] = [value >> 16, (value >> 8) & 255, value & 255];
  return red * 0.299 + green * 0.587 + blue * 0.114 > 150
    ? "#000000"
    : "#ffffff";
}
