import type { Preset } from "@/lib/editor/background";
import type { Tool } from "@/lib/selection";

export type Corner = "bottomLeft" | "bottomRight" | "topLeft" | "topRight";
export type ThumbnailSize = "small" | "medium" | "large";

export interface Settings {
  playSound: boolean;
  copyAfterCapture: boolean;
  saveAfterCapture: boolean;
  folder: string;
  format: "png" | "jpeg";
  quality: number;
  scaleTo1x: boolean;
  convertToSrgb: boolean;
  windowShadow: boolean;
  showGuides: boolean;
  joinLines: boolean;
  showThumbnail: boolean;
  thumbnailCorner: Corner;
  thumbnailSize: ThumbnailSize;
  /** `null` keeps a thumbnail until it is closed. */
  thumbnailSeconds: number | null;
  keepHistory: boolean;
  /** `null` keeps captures until they are deleted by hand. */
  historyDays: number | null;
  presets: Preset[];
  /** Which captures go on a background by themselves. */
  autoBackground: "never" | "windows" | "all";
  /** The name of the preset for them. */
  autoPreset: string | null;
  shortcuts: Partial<Record<Tool, string | null>>;
}

export const TOOL_NAMES: Record<Tool, string> = {
  all: "All capture modes",
  area: "Capture area",
  annotate: "Capture area and annotate",
  window: "Capture window",
  fullscreen: "Capture fullscreen",
  lastArea: "Capture last area",
  scrolling: "Scrolling capture",
  text: "Copy text from an area",
};
