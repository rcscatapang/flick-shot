export type Mode = "area" | "window" | "fullscreen";

/** A stored capture. */
export interface CaptureRecord {
  id: number;
  /** Milliseconds since 1970. */
  takenAt: number;
  mode: Mode;
  /** In pixels. */
  width: number;
  height: number;
  /** Pixels per point. */
  scale: number;
}

export type Card =
  | { kind: "capture"; key: number; record: CaptureRecord }
  | { kind: "notice"; key: number; text: string };
