import {
  ArrowUpRight,
  Circle,
  Crop,
  Focus,
  Hash,
  Highlighter,
  Minus,
  MousePointer2,
  Pencil,
  ScanEye,
  Square,
  Type,
  Wallpaper,
  type LucideIcon,
} from "lucide-react";

import type { Kind, RedactionMethod, TextStyle } from "@/lib/editor/document";

export type EditorTool =
  Exclude<Kind, "image"> | "select" | "crop" | "background";

export const TOOLS: {
  name: EditorTool;
  label: string;
  /** Pressed without Command, Option, or Control. */
  key: string;
  icon: LucideIcon;
}[] = [
  { name: "select", label: "Select", key: "v", icon: MousePointer2 },
  { name: "crop", label: "Crop and turn", key: "c", icon: Crop },
  { name: "background", label: "Background", key: "b", icon: Wallpaper },
  { name: "arrow", label: "Arrow", key: "a", icon: ArrowUpRight },
  { name: "line", label: "Line", key: "l", icon: Minus },
  { name: "rectangle", label: "Rectangle", key: "r", icon: Square },
  { name: "filled", label: "Filled rectangle", key: "f", icon: Square },
  { name: "ellipse", label: "Ellipse", key: "e", icon: Circle },
  { name: "pencil", label: "Pencil", key: "p", icon: Pencil },
  { name: "highlighter", label: "Highlighter", key: "h", icon: Highlighter },
  { name: "text", label: "Text", key: "t", icon: Type },
  { name: "counter", label: "Counter", key: "n", icon: Hash },
  { name: "spotlight", label: "Spotlight", key: "s", icon: Focus },
  { name: "redaction", label: "Redact", key: "x", icon: ScanEye },
];

/** What a new annotation looks like. */
export interface Look {
  color: string;
  size: number;
  textStyle: TextStyle;
  method: RedactionMethod;
}

export const COLORS = [
  "#ff3b30",
  "#ff9500",
  "#ffcc00",
  "#34c759",
  "#007aff",
  "#af52de",
  "#000000",
  "#ffffff",
];

const DEFAULT_LOOK: Look = {
  color: COLORS[0],
  size: 3,
  textStyle: "plain",
  method: "solid",
};

function read<T>(name: string, fallback: T): T {
  try {
    const saved = localStorage.getItem(name);
    return saved ? (JSON.parse(saved) as T) : fallback;
  } catch {
    // The value is damaged, and the next change replaces it.
    return fallback;
  }
}

export function savedLook(): Look {
  return { ...DEFAULT_LOOK, ...read<Partial<Look>>("look", {}) };
}

export function saveLook(look: Look) {
  localStorage.setItem("look", JSON.stringify(look));
}

export function savedColors(): string[] {
  return read<string[]>("colors", []);
}

export function saveColors(colors: string[]) {
  localStorage.setItem("colors", JSON.stringify(colors));
}
