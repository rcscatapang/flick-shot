import type { Tool } from "@/lib/selection";

export interface Settings {
  copyAfterCapture: boolean;
  saveAfterCapture: boolean;
  folder: string;
  format: "png" | "jpeg";
  quality: number;
  scaleTo1x: boolean;
  convertToSrgb: boolean;
  windowShadow: boolean;
  shortcuts: Partial<Record<Tool, string | null>>;
}

export const TOOL_NAMES: Record<Tool, string> = {
  all: "All capture modes",
  area: "Capture area",
  window: "Capture window",
  fullscreen: "Capture fullscreen",
  lastArea: "Capture last area",
};
