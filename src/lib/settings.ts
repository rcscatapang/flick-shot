import type { Tool } from "@/lib/selection";

export type Corner = "bottomLeft" | "bottomRight" | "topLeft" | "topRight";
export type ThumbnailSize = "small" | "medium" | "large";

export interface Settings {
  copyAfterCapture: boolean;
  saveAfterCapture: boolean;
  folder: string;
  format: "png" | "jpeg";
  quality: number;
  scaleTo1x: boolean;
  convertToSrgb: boolean;
  windowShadow: boolean;
  showThumbnail: boolean;
  thumbnailCorner: Corner;
  thumbnailSize: ThumbnailSize;
  /** `null` keeps a thumbnail until it is closed. */
  thumbnailSeconds: number | null;
  shortcuts: Partial<Record<Tool, string | null>>;
}

export const TOOL_NAMES: Record<Tool, string> = {
  all: "All capture modes",
  area: "Capture area",
  window: "Capture window",
  fullscreen: "Capture fullscreen",
  lastArea: "Capture last area",
};
