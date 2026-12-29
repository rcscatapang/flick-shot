import { useEffect, useEffectEvent, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { message, save as saveDialog } from "@tauri-apps/plugin-dialog";
import {
  Copy,
  Download,
  FilePen,
  Redo2,
  ScanText,
  Trash2,
  Undo2,
} from "lucide-react";

import { Button } from "@/components/button";
import { BackgroundPanel } from "@/components/editor/background-panel";
import { CropOptions } from "@/components/editor/crop-options";
import { LookOptions } from "@/components/editor/look-options";
import { Stage } from "@/components/editor/stage";
import { Toolbar } from "@/components/editor/toolbar";
import {
  moveAnnotation,
  redactedAreas,
  removeAnnotation,
  replaceAnnotation,
  visibleArea,
  type Annotation,
  type Document,
  type Kind,
} from "@/lib/editor/document";
import { frameOf } from "@/lib/editor/background";
import {
  amend,
  record as addToHistory,
  redo,
  startHistory,
  undo,
} from "@/lib/editor/history";
import { saveEdit } from "@/lib/editor/save-edit";
import { measureText } from "@/lib/editor/text";
import {
  saveLook,
  savedLook,
  TOOLS,
  type EditorTool,
  type Look,
} from "@/lib/editor/tools";
import type { CaptureRecord } from "@/lib/library";

const ARROWS: Record<string, [right: number, down: number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/**
 * In pixels. WebKit draws nothing on a canvas with more than 268 million, and
 * the stage has up to three that use four bytes for each pixel.
 */
const MAX_CANVAS = 100_000_000;

interface Props {
  record: CaptureRecord;
  image: HTMLImageElement;
  document: Document;
}

export function Editor({ record, image, document: opened }: Props) {
  const [history, setHistory] = useState(() => startHistory(opened));
  const [saved, setSaved] = useState(opened);
  const [tool, setTool] = useState<EditorTool>("arrow");
  const [look, setLook] = useState(savedLook);
  const [selected, setSelected] = useState<number | null>(null);
  const [cropRatio, setCropRatio] = useState<number | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const document = history.present;
  const { scale } = record;
  const chosen = document.annotations.find(({ id }) => id === selected);
  const { area: room, ref: frame } = useRoom();
  const visible =
    tool === "crop"
      ? document.size
      : frameOf(visibleArea(document), document.background, scale);
  const actualSize = 1 / scale;
  const [ownZoom, setOwnZoom] = useState<number | null>(null);
  const asking = useRef(false);
  const fit = Math.min(
    room.width / visible.width,
    room.height / visible.height,
  );
  const zoom = ownZoom ?? Math.max(Math.min(fit, actualSize), 0.01);
  const maxZoom = Math.min(
    8 * actualSize,
    Math.sqrt(MAX_CANVAS / (visible.width * visible.height)) /
      window.devicePixelRatio,
  );

  function change(next: Document) {
    setHistory((before) => addToHistory(before, next));
  }

  function changeTool(next: EditorTool) {
    setTool(next);
    if (next !== "select") setSelected(null);
  }

  /** Changes the look of what comes next, and of the selected annotation. */
  function changeLook(changes: Partial<Look>) {
    const next = { ...look, ...changes };
    setLook(next);
    saveLook(next);
    if (chosen)
      change(replaceAnnotation(document, withLook(chosen, changes, scale)));
  }

  /** Writes the edited picture, which copy, save, drag, and pins then use. */
  async function keep() {
    if (document === saved) return;
    await saveEdit(record.id, document, image, scale);
    setSaved(document);
  }

  /** Returns whether the action worked. */
  async function run(action: () => Promise<string | null>): Promise<boolean> {
    if (busy) return false;
    setBusy(true);
    try {
      setNotice(await action());
      return true;
    } catch (reason) {
      setNotice(String(reason));
      return false;
    } finally {
      setBusy(false);
    }
  }

  const copy = () =>
    run(async () => {
      await keep();
      await invoke("copy_capture", { id: record.id });
      return "Copied";
    });

  const copyText = () =>
    run(async () => {
      await keep();
      await invoke("copy_capture_text", { id: record.id });
      return "Copied the text";
    });

  const save = () =>
    run(async () => {
      await keep();
      return `Saved to ${await invoke<string>("save_capture", { id: record.id })}`;
    });

  /** Saves a file that can be edited again. */
  const saveEditable = () =>
    run(async () => {
      if (redactedAreas(document).length > 0) {
        const answer = await message(
          "The file keeps the original image, so anyone who opens it can remove your redactions.",
          {
            title: "Flick",
            kind: "warning",
            buttons: { ok: "Continue", cancel: "Cancel" },
          },
        );
        if (answer !== "Continue") return null;
      }
      const path = await saveDialog({
        defaultPath: "Capture.flick",
        filters: [{ name: "Flick file", extensions: ["flick"] }],
      });
      if (!path) return null;
      await keep();
      await invoke("save_flick_file", { id: record.id, path });
      return `Saved to ${path}`;
    });

  const done = () =>
    run(async () => {
      await keep();
      await getCurrentWebviewWindow().destroy();
      return null;
    });

  const onClose = useEffectEvent(async () => {
    if (asking.current) return;
    asking.current = true;
    const answer = await message("They are lost if you discard them.", {
      title: "Do you want to keep your changes?",
      buttons: { yes: "Keep", no: "Discard", cancel: "Cancel" },
    });
    asking.current = false;
    if (answer === "Discard") return getCurrentWebviewWindow().destroy();
    const closed = answer === "Keep" && (await done());
    // Quitting Flick asks this too, and must not go on while a change is here.
    if (!closed) await invoke("stay_open");
  });
  const isChanged = useEffectEvent(() => document !== saved);
  useEffect(() => {
    const unlisten = getCurrentWebviewWindow().onCloseRequested((event) => {
      if (!isChanged()) return;
      event.preventDefault();
      void onClose();
    });
    return () => void unlisten.then((stop) => stop());
  }, []);

  function remove() {
    if (chosen) change(removeAnnotation(document, chosen.id));
    setSelected(null);
  }

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const { target } = event;
    if (
      target instanceof HTMLInputElement ||
      target instanceof HTMLSelectElement
    )
      return;
    if (event.metaKey) {
      const command = commands[event.key.toLowerCase()];
      if (!command) return;
      event.preventDefault();
      return void command(event.shiftKey);
    }
    if (event.ctrlKey || event.altKey) return;
    const arrow = ARROWS[event.key];
    if (arrow && chosen) {
      const distance = event.shiftKey ? 10 * scale : 1;
      const [right, down] = arrow;
      const moved = moveAnnotation(chosen, ({ x, y }) => ({
        x: x + right * distance,
        y: y + down * distance,
      }));
      event.preventDefault();
      return change(replaceAnnotation(document, moved));
    }
    if (event.key === "Backspace" || event.key === "Delete") return remove();
    if (event.key === "Escape") return setSelected(null);
    const next = TOOLS.find(({ key }) => key === event.key.toLowerCase());
    if (next) changeTool(next.name);
  });
  const commands: Record<string, (shift: boolean) => unknown> = {
    z: (shift) => setHistory(shift ? redo : undo),
    c: (shift) => (shift ? copyText() : copy()),
    s: (shift) => (shift ? saveEditable() : save()),
    enter: done,
    "=": () => setOwnZoom(Math.min(zoom * 1.25, maxZoom)),
    "-": () => setOwnZoom(Math.max(zoom / 1.25, 0.02)),
    "0": () => setOwnZoom(null),
    "1": () => setOwnZoom(Math.min(actualSize, maxZoom)),
  };
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const kind: Kind | null =
    chosen?.kind ??
    (tool === "select" || tool === "crop" || tool === "background"
      ? null
      : tool);

  return (
    <main className="flex h-screen flex-col bg-background text-sm">
      <header className="flex items-center gap-2 border-b px-3 py-2">
        <Toolbar tool={tool} onChange={changeTool} />
        <span className="flex-1" />
        <Button
          variant="ghost"
          className="w-7 px-0"
          aria-label="Undo"
          title="Undo (⌘Z)"
          disabled={history.past.length === 0}
          onClick={() => setHistory(undo)}
        >
          <Undo2 />
        </Button>
        <Button
          variant="ghost"
          className="w-7 px-0"
          aria-label="Redo"
          title="Redo (⇧⌘Z)"
          disabled={history.future.length === 0}
          onClick={() => setHistory(redo)}
        >
          <Redo2 />
        </Button>
        <Button
          className="w-7 px-0"
          aria-label="Copy text"
          title="Copy text (⇧⌘C)"
          disabled={busy}
          onClick={() => void copyText()}
        >
          <ScanText />
        </Button>
        <Button title="Copy (⌘C)" disabled={busy} onClick={() => void copy()}>
          <Copy /> Copy
        </Button>
        <Button title="Save (⌘S)" disabled={busy} onClick={() => void save()}>
          <Download /> Save
        </Button>
        <Button
          className="w-7 px-0"
          aria-label="Save an editable copy"
          title="Save an editable copy (⇧⌘S)"
          disabled={busy}
          onClick={() => void saveEditable()}
        >
          <FilePen />
        </Button>
        <Button
          variant="primary"
          title="Done (⌘↩)"
          disabled={busy}
          onClick={() => void done()}
        >
          Done
        </Button>
      </header>
      <div className="flex h-11 shrink-0 items-center gap-4 border-b px-3">
        {tool === "crop" && (
          <CropOptions
            document={document}
            scale={scale}
            ratio={cropRatio}
            onRatio={setCropRatio}
            onChange={change}
          />
        )}
        {kind && (
          <LookOptions
            kind={kind}
            look={chosen ? lookOf(chosen, look) : look}
            onChange={changeLook}
            onError={setNotice}
          />
        )}
        {chosen && (
          <Button variant="ghost" title="Delete (⌫)" onClick={remove}>
            <Trash2 /> Delete
          </Button>
        )}
      </div>
      <div className="flex min-h-0 flex-1">
        <div
          ref={frame}
          className="flex min-w-0 flex-1 overflow-auto bg-muted p-6"
        >
          <Stage
            document={document}
            image={image}
            scale={scale}
            zoom={zoom}
            tool={tool}
            look={look}
            cropRatio={cropRatio}
            selected={selected}
            onSelect={setSelected}
            onChange={change}
            onError={setNotice}
          />
        </div>
        {tool === "background" && (
          <BackgroundPanel
            document={document}
            image={image}
            onChange={change}
            onAmend={(next) => setHistory((before) => amend(before, next))}
            onError={setNotice}
          />
        )}
      </div>
      <footer className="flex h-7 shrink-0 items-center justify-between gap-4 border-t px-3 text-xs text-muted-foreground">
        <p role="status" className="truncate">
          {notice}
        </p>
        <button
          type="button"
          title="Fit in the window (⌘0)"
          className="tabular-nums"
          onClick={() => setOwnZoom(null)}
        >
          {Math.round((zoom / actualSize) * 100)}%
        </button>
      </footer>
    </main>
  );
}

function withLook(
  annotation: Annotation,
  { color, size, textStyle, method }: Partial<Look>,
  scale: number,
): Annotation {
  const changed = {
    ...annotation,
    color: color ?? annotation.color,
    size: size ?? annotation.size,
  };
  if (changed.kind === "redaction") {
    return { ...changed, method: method ?? changed.method };
  }
  if (changed.kind !== "text") return changed;
  const style = textStyle ?? changed.style;
  const needed = measureText(
    changed.text,
    { style, size: changed.size },
    scale,
  );
  return { ...changed, style, area: { ...changed.area, ...needed } };
}

function lookOf(annotation: Annotation, look: Look): Look {
  return {
    color: annotation.color,
    size: annotation.size,
    textStyle: annotation.kind === "text" ? annotation.style : look.textStyle,
    method: annotation.kind === "redaction" ? annotation.method : look.method,
  };
}

/** The room that an element has for the image, without its padding. */
function useRoom() {
  const ref = useRef<HTMLDivElement>(null);
  const [area, setArea] = useState({ width: 1, height: 1 });

  useEffect(() => {
    if (!ref.current) return;
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      setArea({ width, height });
    });
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, []);

  return { area, ref };
}
