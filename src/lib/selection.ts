import type { Area, Point } from "@/lib/area";

export type Tool =
  | "area"
  | "annotate"
  | "window"
  | "fullscreen"
  | "lastArea"
  | "text"
  | "scrolling"
  | "all";

export interface WindowArea {
  id: number;
  area: Area;
}

/** What Rust sends when the screen is frozen. */
export interface Session {
  tool: Tool;
  /** Pixels per point. */
  scale: number;
  /** `null` if the pointer is on another display. */
  pointer: Point | null;
  /** From front to back. */
  windows: WindowArea[];
  lastArea: Area | null;
  windowShadow: boolean;
  /** Whether the crosshair and the magnifier always show. */
  guides: boolean;
}

export type Target =
  | { kind: "area"; area: Area }
  | { kind: "window"; id: number; shadow: boolean }
  | { kind: "fullscreen" };

export type OnCapture = (target: Target, delay?: number) => void;

export function displaySize() {
  return { width: window.innerWidth, height: window.innerHeight };
}
