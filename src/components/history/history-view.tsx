import { memo, useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { message, open } from "@tauri-apps/plugin-dialog";
import { ShieldAlert, Trash2 } from "lucide-react";

import { Button } from "@/components/button";
import { Action, CaptureTile } from "@/components/capture/capture-tile";
import { Options } from "@/components/editor/look-options";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { MODE_NAMES, type CaptureRecord, type Mode } from "@/lib/library";

/** Sizes of the grid, in points. */
const TILE = { width: 220, height: 138 };
const ROW = 218;
const GAP = 16;
/** Rows above and below the visible ones that are ready. */
const SPARE = 2;
/** In milliseconds. */
const PREVIEW_DELAY = 80;

const TIME = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
});

export function HistoryView() {
  const [captures, setCaptures] = useState<CaptureRecord[] | null>(null);
  const [mode, setMode] = useState<Mode | "all">("all");
  const [error, setError] = useState<string | null>(null);

  function load() {
    invoke<CaptureRecord[]>("list_captures").then(
      setCaptures,
      (reason: unknown) => setError(String(reason)),
    );
  }
  useTauriEvent("history-changed", load);
  useEffect(load, []);

  async function openFile() {
    const path = await open({
      filters: [{ name: "Flick file", extensions: ["flick"] }],
    });
    if (!path) return;
    invoke("open_flick_file", { path }).then(
      () => setError(null),
      (reason: unknown) => setError(String(reason)),
    );
  }

  const remove = useCallback(async (capture: CaptureRecord) => {
    const answer = await message("Do you want to delete this capture?", {
      title: "Flick",
      buttons: { ok: "Delete", cancel: "Cancel" },
    });
    if (answer !== "Delete") return;
    invoke("delete_capture", { id: capture.id }).catch((reason: unknown) =>
      setError(String(reason)),
    );
  }, []);

  const shown = captures?.filter(
    (capture) => mode === "all" || capture.mode === mode,
  );

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <header className="flex items-center justify-between gap-4 px-4 py-3">
        <Options
          label="Kind of capture"
          value={mode}
          options={{ all: "All", ...MODE_NAMES }}
          onChange={setMode}
        />
        <Button onClick={() => void openFile()}>Open file…</Button>
      </header>
      {error && (
        <p role="alert" className="px-4 pb-3 text-sm text-destructive">
          {error}
        </p>
      )}
      {shown?.length === 0 && (
        <p className="m-auto pb-16 text-sm text-muted-foreground">
          {mode === "all"
            ? "Your captures appear here."
            : "There are no captures of this kind."}
        </p>
      )}
      {shown && shown.length > 0 && <Grid captures={shown} onRemove={remove} />}
    </div>
  );
}

interface GridProps {
  captures: CaptureRecord[];
  onRemove: (capture: CaptureRecord) => Promise<void>;
}

/** Holds only the rows that are visible, so a long history stays fast. */
function Grid({ captures, onRemove }: GridProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState({ width: 0, height: 0 });
  const [firstRow, setFirstRow] = useState(0);

  useEffect(() => {
    if (!ref.current) return;
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      setRoom({ width, height });
    });
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, []);

  const columns = Math.max(
    Math.floor((room.width + GAP) / (TILE.width + GAP)),
    1,
  );
  const rows = Math.ceil(captures.length / columns);
  const start = Math.max(firstRow - SPARE, 0);
  const end = firstRow + Math.ceil(room.height / ROW) + SPARE;
  const visible = captures.slice(start * columns, end * columns);

  return (
    <div
      ref={ref}
      className="min-h-0 flex-1 overflow-y-auto px-4"
      onScroll={(event) =>
        setFirstRow(Math.floor(event.currentTarget.scrollTop / ROW))
      }
    >
      <ul className="relative" style={{ height: rows * ROW }}>
        {visible.map((capture, index) => {
          const place = start * columns + index;
          return (
            <li
              key={capture.id}
              className="absolute"
              style={{
                left: (place % columns) * (TILE.width + GAP),
                top: Math.floor(place / columns) * ROW,
                width: TILE.width,
              }}
            >
              <Item capture={capture} onRemove={onRemove} />
            </li>
          );
        })}
      </ul>
    </div>
  );
}

interface ItemProps {
  capture: CaptureRecord;
  onRemove: (capture: CaptureRecord) => Promise<void>;
}

/** Scrolling renders only the rows that are new. */
const Item = memo(function Item({ capture, onRemove }: ItemProps) {
  return (
    <>
      <CaptureTile record={capture} {...TILE} previewDelay={PREVIEW_DELAY}>
        <Action label="Delete" onClick={() => void onRemove(capture)}>
          <Trash2 />
        </Action>
      </CaptureTile>
      <p className="mt-1.5 flex items-center gap-1 px-1 text-xs text-muted-foreground">
        <span className="truncate">{TIME.format(capture.takenAt)}</span>
        {capture.redacted && (
          <span
            role="img"
            aria-label="Holds the original"
            title="Flick still stores the original without redactions. Delete the capture to remove it."
          >
            <ShieldAlert className="size-3.5" />
          </span>
        )}
      </p>
    </>
  );
});
