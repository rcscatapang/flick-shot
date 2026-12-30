import type { Kind, RedactionMethod, TextStyle } from "@/lib/editor/document";
import { readSaved } from "../saved.ts";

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

/** What a tool draws, or `null` if it does not draw. */
export function drawnBy(tool: EditorTool): Kind | null {
  return tool === "select" || tool === "crop" || tool === "background"
    ? null
    : tool;
}

interface Traits {
  color: boolean;
  /** Whether the size changes anything. */
  size: boolean;
  /** Whether its tool moves a mark that a person presses with it. */
  movesMarks: boolean;
  /** Whether it covers an area that a person also draws on. */
  covers: boolean;
}

const MARK: Traits = {
  color: true,
  size: true,
  movesMarks: true,
  covers: false,
};

const TRAITS: Record<Kind, Traits> = {
  arrow: MARK,
  line: MARK,
  rectangle: MARK,
  filled: { ...MARK, size: false, covers: true },
  ellipse: MARK,
  // Strokes often start on another one, as in handwriting.
  pencil: { ...MARK, movesMarks: false },
  highlighter: { ...MARK, movesMarks: false },
  text: { ...MARK, movesMarks: false },
  counter: MARK,
  spotlight: { ...MARK, color: false, size: false },
  redaction: { ...MARK, covers: true },
  image: { ...MARK, color: false, size: false, covers: true },
};

/** Whether a tool draws, but moves a mark that a person presses with it. */
export function drawsAndMoves(tool: EditorTool): boolean {
  const kind = drawnBy(tool);
  return kind !== null && TRAITS[kind].movesMarks;
}

export function coversArea(kind: Kind): boolean {
  return TRAITS[kind].covers;
}

/** A redaction has either a color or blocks with a size. */
export function hasColor(kind: Kind, method: RedactionMethod): boolean {
  if (kind === "redaction") return method === "solid";
  return TRAITS[kind].color;
}

export function hasSize(kind: Kind, method: RedactionMethod): boolean {
  if (kind === "redaction") return method !== "solid";
  return TRAITS[kind].size;
}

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

/** What a person chose last. `size` is for a kind without its own. */
export interface Choices extends Look {
  sizes: Partial<Record<Kind, number>>;
}

const DEFAULT_CHOICES: Choices = {
  color: COLORS[0],
  size: 3,
  sizes: {},
  textStyle: "plain",
  method: "solid",
};

export function savedChoices(): Choices {
  return { ...DEFAULT_CHOICES, ...readSaved<Partial<Choices>>("look", {}) };
}

export function saveChoices(choices: Choices) {
  localStorage.setItem("look", JSON.stringify(choices));
}

export function lookFor({ sizes, ...look }: Choices, kind: Kind | null): Look {
  return { ...look, size: (kind && sizes[kind]) ?? look.size };
}

export function savedColors(): string[] {
  return readSaved<string[]>("colors", []);
}

export function saveColors(colors: string[]) {
  localStorage.setItem("colors", JSON.stringify(colors));
}
