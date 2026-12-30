import { RATIOS } from "./editor/background.ts";
import { readSaved } from "./saved.ts";

/** The icons are SF Symbols. */
export const MODES = {
  area: { label: "Area", icon: "rectangle.dashed" },
  window: { label: "Window", icon: "macwindow" },
  fullscreen: { label: "Fullscreen", icon: "display" },
};

export type Mode = keyof typeof MODES;
export type Ratio = keyof typeof RATIOS;

/** What "All Capture Modes" starts with: the choices from the last time. */
export interface CaptureChoices {
  mode: Mode;
  /** `null` allows any ratio. */
  ratio: Ratio | null;
}

const NAME = "capture-choices";

/** A value that this version does not know falls back to its default. */
export function savedCaptureChoices(): CaptureChoices {
  const saved = readSaved<Record<string, unknown> | null>(NAME, null);
  return {
    mode: isKeyOf(MODES, saved?.mode) ? saved.mode : "area",
    ratio: isKeyOf(RATIOS, saved?.ratio) ? saved.ratio : null,
  };
}

function isKeyOf<T extends object>(known: T, name: unknown): name is keyof T {
  return typeof name === "string" && Object.hasOwn(known, name);
}

export function saveCaptureChoices(choices: CaptureChoices) {
  localStorage.setItem(NAME, JSON.stringify(choices));
}
