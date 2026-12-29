export type Mode = "area" | "window" | "fullscreen" | "scrolling";

/** A stored capture. */
export interface CaptureRecord {
  id: number;
  /** Milliseconds since 1970. */
  takenAt: number;
  mode: Mode;
  /** The size after an edit, in pixels. */
  width: number;
  height: number;
  /** Pixels per point. */
  scale: number;
  /** Grows with each edit. It is 0 before the first. */
  version: number;
  /** The original still holds what a redaction hides. */
  redacted: boolean;
}

export const MODE_NAMES: Record<Mode, string> = {
  area: "Area",
  window: "Window",
  fullscreen: "Fullscreen",
  scrolling: "Scrolling",
};

/** What was read in a picture. */
export interface Found {
  lines: string[];
  /** What QR codes and barcodes hold. */
  codes: string[];
}

export type Card =
  | { kind: "capture"; key: number; record: CaptureRecord }
  | { kind: "notice"; key: number; text: string }
  | { kind: "text"; key: number; found: Found; copied: string };
