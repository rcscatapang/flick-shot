import type { Kind, RedactionMethod, TextStyle } from "@/lib/editor/document";

export type EditorTool =
  Exclude<Kind, "image"> | "select" | "crop" | "background";

export const TOOLS: {
  name: EditorTool;
  label: string;
  /** Pressed without Command, Option, or Control. */
  key: string;
  /** An SF Symbol. */
  icon: string;
  /** A line comes before it. */
  startsGroup?: boolean;
}[] = [
  { name: "select", label: "Select", key: "v", icon: "cursorarrow" },
  { name: "crop", label: "Crop and turn", key: "c", icon: "crop" },
  { name: "background", label: "Background", key: "b", icon: "photo.artframe" },
  {
    name: "arrow",
    label: "Arrow",
    key: "a",
    icon: "arrow.up.right",
    startsGroup: true,
  },
  { name: "line", label: "Line", key: "l", icon: "line.diagonal" },
  { name: "rectangle", label: "Rectangle", key: "r", icon: "rectangle" },
  {
    name: "filled",
    label: "Filled rectangle",
    key: "f",
    icon: "rectangle.fill",
  },
  { name: "ellipse", label: "Ellipse", key: "e", icon: "circle" },
  {
    name: "pencil",
    label: "Pencil",
    key: "p",
    icon: "scribble",
    startsGroup: true,
  },
  { name: "highlighter", label: "Highlighter", key: "h", icon: "highlighter" },
  {
    name: "text",
    label: "Text",
    key: "t",
    icon: "textformat",
    startsGroup: true,
  },
  { name: "counter", label: "Counter", key: "n", icon: "1.circle" },
  {
    name: "spotlight",
    label: "Spotlight",
    key: "s",
    icon: "flashlight.on.fill",
    startsGroup: true,
  },
  { name: "redaction", label: "Redact", key: "x", icon: "eye.slash" },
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
