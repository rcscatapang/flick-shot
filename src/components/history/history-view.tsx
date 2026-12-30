import { useCallback, useEffect, useEffectEvent, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { message } from "@tauri-apps/plugin-dialog";

import { CaptureGrid } from "@/components/history/capture-grid";
import { EmptyLibrary } from "@/components/history/empty-library";
import { ScreenPermission } from "@/components/screen-permission";
import { ToolbarButton, ToolbarGroup } from "@/components/toolbar";
import { useSize } from "@/hooks/use-size";
import {
  neighbor,
  NOTHING,
  rowsOf,
  sectionsOf,
  select,
  type Selection,
} from "@/lib/grid";
import { ARROWS } from "@/lib/keys";
import {
  countOf,
  KIND_NAMES,
  type CaptureRecord,
  type Kinds,
} from "@/lib/library";
import { showMenu } from "@/lib/show-menu";

/** The narrowest item, in points. Items grow until they fill the row. */
const MIN_WIDTH = 168;
/** How long a button shows that it worked, in milliseconds. */
const DONE_TIME = 1200;
/** The most captures that open or pin without a question. Each gets a window. */
const MANY = 10;

const COMMANDS = {
  open: "open_editor",
  copy: "copy_capture",
  text: "copy_capture_text",
  pin: "pin_capture",
  save: "save_capture",
};
type Command = keyof typeof COMMANDS;

interface Props {
  kind: Kinds;
  /** `null` until they are loaded. */
  captures: CaptureRecord[] | null;
  error: string | null;
  onError: (message: string | null) => void;
}

export function HistoryView({ kind, captures, error, onError }: Props) {
  const [selection, setSelection] = useState(NOTHING);
  const [done, setDone] = useState<Command | null>(null);
  const { ref, size: room } = useSize();
  const { ref: top, size: topSize } = useSize();

  const shown = (captures ?? []).filter(
    ({ mode }) => kind === "all" || mode === kind,
  );
  const columns = Math.max(Math.floor(room.width / MIN_WIDTH), 1);
  const sections = sectionsOf(shown, new Date());
  const layout = rowsOf(sections, columns);
  const order = sections.flatMap(({ captures }) =>
    captures.map(({ id }) => id),
  );
  // A capture can be deleted while it is selected.
  const ids = order.filter((id) => selection.ids.includes(id));
  const one = ids.length === 1;

  async function run(command: Command, on = ids) {
    try {
      if (!(await agreesTo(command, on.length))) return;
      for (const id of on) await invoke(COMMANDS[command], { id });
      onError(null);
      setDone(command);
      setTimeout(() => setDone(null), DONE_TIME);
    } catch (reason) {
      onError(String(reason));
    }
  }

  async function remove(on = ids) {
    if (on.length === 0) return;
    const what = on.length === 1 ? "this capture" : countOf(on.length);
    const answer = await message("You can't undo this.", {
      title: `Delete ${what}?`,
      kind: "warning",
      buttons: { ok: "Delete", cancel: "Cancel" },
    });
    if (answer !== "Delete") return;
    try {
      for (const id of on) await invoke("delete_capture", { id });
      onError(null);
    } catch (reason) {
      onError(String(reason));
    }
  }

  const press = useEffectEvent((event: React.MouseEvent, id: number) => {
    const { metaKey, shiftKey } = event;
    const isPlain = !metaKey && !shiftKey;
    // A drag can start here, and must not lose the others.
    if (isPlain && ids.length > 1 && ids.includes(id)) return;
    setSelection(select({ ...selection, ids }, id, order, event));
  });

  const openMenu = useEffectEvent((id: number) => {
    const on = ids.includes(id) ? ids : [id];
    if (on !== ids) setSelection({ ids: on, anchor: id });
    const single = on.length === 1;
    void showMenu([
      { text: "Open", action: () => void run("open", on) },
      "separator",
      {
        text: "Copy",
        accelerator: "Command+C",
        enabled: single,
        action: () => void run("copy", on),
      },
      {
        text: "Copy Text",
        accelerator: "Command+Shift+C",
        enabled: single,
        action: () => void run("text", on),
      },
      {
        text: "Save",
        accelerator: "Command+S",
        action: () => void run("save", on),
      },
      { text: "Pin to Screen", action: () => void run("pin", on) },
      "separator",
      {
        text: "Delete…",
        accelerator: "Command+Backspace",
        action: () => void remove(on),
      },
    ]).catch((reason: unknown) => onError(String(reason)));
  });

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (event.target instanceof HTMLButtonElement && event.key === "Enter")
      return;
    const arrow = ARROWS[event.key];
    let next: Selection | null = null;
    if (arrow && !event.metaKey) {
      const from = ids.length > 1 ? selection.anchor : (ids[0] ?? null);
      const id = neighbor(layout.rows, from, arrow);
      if (id !== null) next = { ids: [id], anchor: id };
    } else if (event.key === "Escape") {
      next = NOTHING;
    } else if (event.key === "Enter") {
      void run("open");
    } else if (event.key === "Backspace" || event.key === "Delete") {
      void remove();
    } else if (event.metaKey && event.key === "a") {
      next = { ids: order, anchor: order[0] ?? null };
    } else if (event.metaKey && event.key === "s") {
      void run("save");
    } else if (event.metaKey && event.key.toLowerCase() === "c") {
      if (one) void run(event.shiftKey ? "text" : "copy");
    } else {
      return;
    }
    event.preventDefault();
    if (next) setSelection(next);
  });
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // The items keep these, so that a new selection does not render all of them.
  const onPress = useCallback(
    (event: React.MouseEvent, id: number) => press(event, id),
    [],
  );
  const onMenu = useCallback((id: number) => openMenu(id), []);
  const onOpen = useCallback((id: number) => {
    invoke("open_editor", { id }).catch((reason: unknown) =>
      onError(String(reason)),
    );
  }, []);

  return (
    <section
      aria-label={KIND_NAMES[kind]}
      className="relative min-w-0 flex-1 bg-background"
    >
      {captures && shown.length === 0 && (
        <EmptyLibrary kind={kind} covered={topSize.height} />
      )}
      <CaptureGrid
        ref={ref}
        layout={layout}
        columns={columns}
        height={room.height}
        covered={topSize.height}
        selected={ids}
        onClear={() => setSelection(NOTHING)}
        onPress={onPress}
        onOpen={onOpen}
        onMenu={onMenu}
        onError={onError}
      />
      {/* The captures scroll below it, and fade out before they reach the title. A
          message needs a plain background. */}
      <div
        ref={top}
        className="absolute inset-x-0 top-0 isolate bg-linear-to-b from-background from-40% to-transparent has-[[role=alert]]:bg-background"
      >
        {/* The title has no glass of its own, so it needs more cover. */}
        <div className="pointer-events-none absolute top-0 left-0 -z-10 h-24 w-80 bg-radial-[farthest-side_at_0_0] from-background from-60% to-transparent" />
        <header
          data-tauri-drag-region="deep"
          className="flex h-15 shrink-0 items-center gap-2.5 pr-3.5 pl-4"
        >
          <div className="min-w-0 flex-1">
            <h1 className="truncate text-base font-semibold">
              {KIND_NAMES[kind]}
            </h1>
            <p role="status" className="text-xs text-muted-foreground">
              {summary(shown.length, ids.length)}
            </p>
          </div>
          <ToolbarGroup label="Edit">
            <ToolbarButton
              icon="pencil.tip.crop.circle"
              label="Annotate"
              keys="↩"
              disabled={ids.length === 0}
              onClick={() => void run("open")}
            />
            <ToolbarButton
              icon="pin"
              label="Pin to the screen"
              disabled={ids.length === 0}
              onClick={() => void run("pin")}
            />
          </ToolbarGroup>
          <ToolbarGroup label="Export">
            <ToolbarButton
              icon="doc.on.doc"
              label="Copy"
              keys="⌘C"
              done={done === "copy"}
              disabled={!one}
              onClick={() => void run("copy")}
            />
            <ToolbarButton
              icon="text.viewfinder"
              label="Copy text"
              keys="⇧⌘C"
              done={done === "text"}
              disabled={!one}
              onClick={() => void run("text")}
            />
            <ToolbarButton
              icon="square.and.arrow.down"
              label="Save"
              keys="⌘S"
              done={done === "save"}
              disabled={ids.length === 0}
              onClick={() => void run("save")}
            />
          </ToolbarGroup>
          <ToolbarGroup label="Delete">
            <ToolbarButton
              icon="trash"
              label="Delete"
              keys="⌫"
              disabled={ids.length === 0}
              onClick={() => void remove()}
            />
          </ToolbarGroup>
        </header>
        <ScreenPermission />
        {error && (
          <p
            role="alert"
            className="mx-4 mb-2 rounded-xl bg-destructive/10 px-3 py-2 wrap-anywhere text-destructive select-text"
          >
            {error}
          </p>
        )}
      </div>
    </section>
  );
}

/** Asks before a command opens many windows. */
async function agreesTo(command: Command, count: number): Promise<boolean> {
  const opensWindows = command === "open" || command === "pin";
  if (!opensWindows || count <= MANY) return true;
  const action = command === "open" ? "Open" : "Pin";
  const answer = await message("Each one gets its own window.", {
    title: `${action} ${countOf(count)}?`,
    buttons: { ok: action, cancel: "Cancel" },
  });
  return answer === action;
}

function summary(shown: number, selected: number): string {
  if (selected === 0) return countOf(shown);
  return `${selected.toLocaleString()} of ${shown.toLocaleString()} selected`;
}
