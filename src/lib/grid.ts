import type { CaptureRecord } from "@/lib/library";

export interface Section {
  title: string;
  captures: CaptureRecord[];
}

/** A line of the grid. `top` is its distance from the start, in points. */
export type Row =
  | { kind: "title"; top: number; title: string }
  | { kind: "captures"; top: number; captures: CaptureRecord[] };

export const TITLE_HEIGHT = 40;
export const ROW_HEIGHT = 192;

const MONTH = new Intl.DateTimeFormat(undefined, {
  month: "long",
  year: "numeric",
});

/** From newest to oldest, by the day that they were taken. */
export function sectionsOf(captures: CaptureRecord[], now: Date): Section[] {
  const sections: Section[] = [];
  const sorted = captures.toSorted((a, b) => b.takenAt - a.takenAt);
  for (const capture of sorted) {
    const title = titleOf(new Date(capture.takenAt), now);
    const last = sections.at(-1);
    if (last?.title === title) last.captures.push(capture);
    else sections.push({ title, captures: [capture] });
  }
  return sections;
}

function titleOf(taken: Date, now: Date): string {
  /** The start of the day, some days ago. Days are not always 24 hours long. */
  const daysAgo = (days: number) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() - days);
  if (taken >= daysAgo(0)) return "Today";
  if (taken >= daysAgo(1)) return "Yesterday";
  if (taken >= daysAgo(7)) return "Previous 7 Days";
  if (taken >= daysAgo(30)) return "Previous 30 Days";
  return MONTH.format(taken);
}

export function rowsOf(sections: Section[], columns: number) {
  const rows: Row[] = [];
  let top = 0;
  for (const { title, captures } of sections) {
    rows.push({ kind: "title", top, title });
    top += TITLE_HEIGHT;
    for (let start = 0; start < captures.length; start += columns) {
      const inRow = captures.slice(start, start + columns);
      rows.push({ kind: "captures", top, captures: inRow });
      top += ROW_HEIGHT;
    }
  }
  return { rows, height: top };
}

/** The capture that an arrow key goes to from the one with the id `from`. */
export function neighbor(
  rows: Row[],
  from: number | null,
  [right, down]: [right: number, down: number],
): number | null {
  const lines = rows.flatMap((row) =>
    row.kind === "captures" ? [row.captures.map(({ id }) => id)] : [],
  );
  const line = lines.findIndex((ids) => ids.includes(from ?? NaN));
  if (line === -1) return lines[0]?.[0] ?? null;
  const all = lines.flat();
  if (right !== 0) return all[all.indexOf(from!) + right] ?? from;
  const next = lines[line + down];
  // A shorter line ends before this column.
  return next?.[lines[line].indexOf(from!)] ?? next?.at(-1) ?? from;
}

/** What is chosen, and where a range starts. */
export interface Selection {
  ids: number[];
  anchor: number | null;
}

export const NOTHING: Selection = { ids: [], anchor: null };

/** A click with Command adds or removes one. Shift takes everything in between. */
export function select(
  { ids, anchor }: Selection,
  id: number,
  order: number[],
  { metaKey, shiftKey }: Pick<MouseEvent, "metaKey" | "shiftKey">,
): Selection {
  if (metaKey) {
    const others = ids.filter((other) => other !== id);
    const removed = others.length < ids.length;
    return { ids: removed ? others : [...ids, id], anchor: id };
  }
  const from = order.indexOf(anchor ?? NaN);
  if (!shiftKey || from === -1) return { ids: [id], anchor: id };
  const to = order.indexOf(id);
  return {
    ids: order.slice(Math.min(from, to), Math.max(from, to) + 1),
    anchor,
  };
}
