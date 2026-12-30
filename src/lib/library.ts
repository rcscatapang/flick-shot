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
  /** Whether history holds it. Otherwise it goes when nothing shows it. */
  kept: boolean;
}

/** What the library shows. */
export type Kinds = Mode | "all";

export const KIND_NAMES: Record<Kinds, string> = {
  all: "All Captures",
  area: "Areas",
  window: "Windows",
  fullscreen: "Fullscreen",
  scrolling: "Scrolling",
};

/** SF Symbols. */
export const KIND_ICONS: Record<Kinds, string> = {
  all: "photo.on.rectangle",
  area: "rectangle.dashed",
  window: "macwindow",
  fullscreen: "display",
  scrolling: "scroll",
};

export function countOf(captures: number): string {
  const noun = captures === 1 ? "capture" : "captures";
  return `${captures.toLocaleString()} ${noun}`;
}

/** What was read in a picture. */
export interface Found {
  lines: string[];
  /** What QR codes and barcodes hold. */
  codes: string[];
}

export type Card =
  | { kind: "capture"; key: number; record: CaptureRecord }
  | {
      kind: "notice";
      key: number;
      text: string;
      /** Closes by itself. */
      passing: boolean;
    }
  | { kind: "text"; key: number; found: Found; copied: string };
