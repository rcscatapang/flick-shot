import { useRef, useState, type PointerEvent, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Copy, Download, Pencil, Pin, X } from "lucide-react";

import { useAutoClose } from "@/components/thumbnails/use-auto-close";
import { usePreview } from "@/hooks/use-preview";
import type { CaptureRecord } from "@/lib/library";

/** How far the pointer moves before a press becomes a drag. */
const DRAG_DISTANCE = 4;

interface Props {
  record: CaptureRecord;
  /** In points. */
  width: number;
  seconds: number | null;
  onClose: () => void;
}

export function CaptureCard({ record, width, seconds, onClose }: Props) {
  const preview = usePreview(record, width * 2);
  const [done, setDone] = useState<"copy" | "save" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const press = useRef<{ x: number; y: number; file: Promise<string> }>(null);

  useAutoClose(seconds, dragging, onClose);

  async function run(action: "copy" | "save") {
    try {
      await invoke(`${action}_capture`, { id: record.id });
      setError(null);
      setDone(action);
      setTimeout(() => setDone(null), 1200);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function open() {
    try {
      await invoke("open_editor", { id: record.id });
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function pin() {
    try {
      await invoke("pin_capture", { id: record.id });
      onClose();
    } catch (reason) {
      setError(String(reason));
    }
  }

  function startPress(event: PointerEvent) {
    if (event.button !== 0) return;
    const file = invoke<string>("prepare_drag", { id: record.id });
    // A press without a drag never waits for the file.
    file.catch((reason: unknown) => setError(String(reason)));
    press.current = { x: event.clientX, y: event.clientY, file };
  }

  async function drag(event: PointerEvent) {
    const start = press.current;
    if (!start) return;
    const moved = Math.hypot(event.clientX - start.x, event.clientY - start.y);
    if (moved < DRAG_DISTANCE) return;
    press.current = null;
    setDragging(true);
    try {
      const file = await start.file;
      if (await invoke<boolean>("drag_capture", { id: record.id, file })) {
        onClose();
      }
    } catch (reason) {
      setError(String(reason));
    } finally {
      setDragging(false);
    }
  }

  const height = Math.round(
    Math.min(
      Math.max((width * record.height) / record.width, 44),
      width * 0.75,
    ),
  );

  return (
    <article className="overflow-hidden rounded-lg border bg-popover text-popover-foreground">
      <div
        className="relative flex items-center justify-center bg-muted"
        style={{ height }}
        onPointerDown={startPress}
        onPointerMove={(event) => void drag(event)}
        onPointerUp={() => (press.current = null)}
        onDoubleClick={() => void open()}
      >
        {preview && (
          <img
            src={preview}
            alt="The capture"
            draggable={false}
            className="max-h-full max-w-full object-contain"
          />
        )}
        {error && (
          <p
            role="alert"
            className="absolute inset-0 overflow-y-auto bg-popover/95 p-2 text-xs text-destructive"
          >
            {error}
          </p>
        )}
      </div>
      <div className="flex items-center gap-0.5 border-t p-1">
        <Action label="Copy" onClick={() => void run("copy")}>
          {done === "copy" ? <Check /> : <Copy />}
        </Action>
        <Action label="Save" onClick={() => void run("save")}>
          {done === "save" ? <Check /> : <Download />}
        </Action>
        <Action label="Annotate" onClick={() => void open()}>
          <Pencil />
        </Action>
        <Action label="Pin" onClick={() => void pin()}>
          <Pin />
        </Action>
        <span className="flex-1" />
        <Action label="Close" onClick={onClose}>
          <X />
        </Action>
      </div>
    </article>
  );
}

interface ActionProps {
  label: string;
  onClick: () => void;
  children: ReactNode;
}

function Action({ label, onClick, children }: ActionProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className="flex size-6 items-center justify-center rounded-sm text-muted-foreground hover:bg-accent hover:text-accent-foreground active:bg-accent [&_svg]:size-3.5"
    >
      {children}
    </button>
  );
}
