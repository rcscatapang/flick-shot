import { useEffect, useEffectEvent, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { message, save as saveDialog } from "@tauri-apps/plugin-dialog";

import { Button } from "@/components/button";
import { BackgroundPanel } from "@/components/editor/background-panel";
import { CropOptions } from "@/components/editor/crop-options";
import { LookOptions } from "@/components/editor/look-options";
import { Stage } from "@/components/editor/stage";
import { Toolbar } from "@/components/editor/toolbar";
import { ZoomControl } from "@/components/editor/zoom-control";
import { Icon } from "@/components/icon";
import { ToolbarButton, ToolbarGroup } from "@/components/toolbar";
import { useSize } from "@/hooks/use-size";
import {
  hasRedactions,
  moveAnnotation,
  removeAnnotation,
  replaceAnnotation,
  visibleArea,
  type Annotation,
  type Document,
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
  drawnBy,
  hasSize,
  lookFor,
  saveChoices,
  savedChoices,
  TOOLS,
  type Choices,
  type EditorTool,
  type Look,
} from "@/lib/editor/tools";
import { ARROWS } from "@/lib/keys";
import type { CaptureRecord } from "@/lib/library";
import { showMenu } from "@/lib/show-menu";

/**
 * In pixels. The stage has up to three canvases of this size, which use four
 * bytes for each pixel, and a spotlight draws all of them for each frame.
 */
const MAX_CANVAS = 60_000_000;
/** Points on the screen for each pixel of the image. */
const MIN_ZOOM = 0.01;

/** What to do with a tool that has no options. */
const HINTS: Partial<Record<EditorTool, string>> = {
  select: "Click an annotation to move or change it.",
  background: "Choose a background on the right.",
};

/** A message below the picture. A saved file can be shown in Finder. */
type Notice =
  { kind: "message"; text: string } | { kind: "saved"; path: string };

interface Props {
  record: CaptureRecord;
  image: HTMLImageElement;
  document: Document;
}

export function Editor({ record, image, document: opened }: Props) {
  const [history, setHistory] = useState(() => startHistory(opened));
  const [saved, setSaved] = useState(opened);
  const [tool, setTool] = useState<EditorTool>("arrow");
  const [choices, setChoices] = useState(savedChoices);
  const [selected, setSelected] = useState<number | null>(null);
  const [cropRatio, setCropRatio] = useState<number | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [busy, setBusy] = useState(false);

  const document = history.present;
  const { scale } = record;
  const chosen = document.annotations.find(({ id }) => id === selected);
  const drawn = drawnBy(tool);
  const kind = chosen?.kind ?? drawn;
  /** What the next annotation looks like. */
  const look = lookFor(choices, drawn);
  const shownLook = chosen ? lookOf(chosen, choices) : look;
  const { size: room, ref: frame } = useSize();
  const visible =
    tool === "crop"
      ? document.size
      : frameOf(visibleArea(document), document.background, scale);
  const actualSize = 1 / scale;
  const [ownZoom, setOwnZoom] = useState<number | null>(null);
  const [heldZoom, setHeldZoom] = useState<number | null>(null);
  const asking = useRef(false);
  const fit = Math.min(
    room.width / visible.width,
    room.height / visible.height,
  );
  const maxZoom = Math.min(
    8 * actualSize,
    Math.sqrt(MAX_CANVAS / (visible.width * visible.height)) /
      window.devicePixelRatio,
  );
  const fitZoom = Math.max(Math.min(fit, actualSize), MIN_ZOOM);
  const zoom = Math.min(heldZoom ?? ownZoom ?? fitZoom, maxZoom);

  /**
   * Keeps the zoom until the pointer is up. A new zoom draws the whole image
   * again, which is too slow for each step of a slider.
   */
  function holdZoom() {
    setHeldZoom(zoom);
    window.addEventListener("pointerup", () => setHeldZoom(null), {
      once: true,
    });
  }

  function change(next: Document) {
    setHistory((before) => addToHistory(before, next));
  }

  function changeTool(next: EditorTool) {
    setTool(next);
    if (next !== "select") setSelected(null);
  }

  /** Changes the look of what comes next, and of the selected annotation. */
  function changeLook(changes: Partial<Look>) {
    const { size, ...others } = changes;
    const next = { ...choices, ...others };
    if (size && kind) next.sizes = { ...choices.sizes, [kind]: size };
    setChoices(next);
    saveChoices(next);
    if (chosen)
      change(replaceAnnotation(document, withLook(chosen, changes, scale)));
  }

  /** `null` takes the last message away. */
  function showMessage(text: string | null) {
    setNotice(text === null ? null : { kind: "message", text });
  }

  /**
   * Writes the edited picture, which copy, save, drag, and pins then use. Rust
   * also puts it in place of the capture on the clipboard and in the folder.
   */
  async function keep() {
    if (document === saved) return;
    await saveEdit(record.id, document, image, scale);
    setSaved(document);
  }

  /** Returns whether the action worked. */
  async function run(action: () => Promise<Notice | null>): Promise<boolean> {
    if (busy) return false;
    setBusy(true);
    try {
      setNotice(await action());
      return true;
    } catch (reason) {
      showMessage(String(reason));
      return false;
    } finally {
      setBusy(false);
    }
  }

  const copy = () =>
    run(async () => {
      await keep();
      await invoke("copy_capture", { id: record.id });
      return { kind: "message", text: "Copied" };
    });

  const copyText = () =>
    run(async () => {
      await keep();
      await invoke("copy_capture_text", { id: record.id });
      return { kind: "message", text: "Copied the text" };
    });

  const save = () =>
    run(async () => {
      await keep();
      const path = await invoke<string>("save_capture", { id: record.id });
      return { kind: "saved", path };
    });

  /** Saves a file that can be edited again. */
  const saveEditable = () =>
    run(async () => {
      if (hasRedactions(document)) {
        const answer = await message(
          "The file keeps the original image, so anyone who opens it can remove your redactions.",
          {
            title: "Save a copy that shows what you redacted?",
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
      return { kind: "saved", path };
    });

  const showInFinder = (path: string) =>
    run(async () => {
      await invoke("show_in_finder", { path });
      return { kind: "saved", path };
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

  const zoomIn = () => setOwnZoom(Math.min(zoom * 1.25, maxZoom));
  const zoomOut = () => setOwnZoom(Math.max(zoom / 1.25, MIN_ZOOM));
  const fitInWindow = () => setOwnZoom(null);
  const showActualSize = () => setOwnZoom(Math.min(actualSize, maxZoom));

  const openMore = () =>
    showMenu([
      {
        text: "Copy Text",
        accelerator: "Command+Shift+C",
        action: () => void copyText(),
      },
      {
        text: "Save an Editable Copy…",
        accelerator: "Command+Shift+S",
        action: () => void saveEditable(),
      },
    ]);

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const { target } = event;
    if (isTextField(target)) return;
    if (event.metaKey) {
      const command = commands[event.key.toLowerCase()];
      if (!command) return;
      event.preventDefault();
      return void command(event.shiftKey);
    }
    if (event.ctrlKey || event.altKey) return;
    // These use the arrow keys and letters themselves.
    if (
      target instanceof HTMLInputElement ||
      target instanceof HTMLSelectElement
    )
      return;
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
    if (/^[1-5]$/.test(event.key)) {
      if (kind && hasSize(kind, shownLook.method))
        changeLook({ size: Number(event.key) });
      return;
    }
    const next = TOOLS.find(({ key }) => key === event.key.toLowerCase());
    if (next) changeTool(next.name);
  });
  const commands: Record<string, (shift: boolean) => unknown> = {
    z: (shift) => setHistory(shift ? redo : undo),
    c: (shift) => (shift ? copyText() : copy()),
    s: (shift) => (shift ? saveEditable() : save()),
    enter: done,
    "=": zoomIn,
    "-": zoomOut,
    "0": fitInWindow,
    "1": showActualSize,
  };
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <main className="flex h-screen flex-col bg-background">
      {/* The buttons of the window are at the left. */}
      <header
        data-tauri-drag-region="deep"
        className="flex h-13 shrink-0 items-center gap-2.5 pr-3 pl-22"
      >
        <ToolbarGroup label="History">
          <ToolbarButton
            icon="arrow.uturn.backward"
            label="Undo"
            keys="⌘Z"
            disabled={history.past.length === 0}
            onClick={() => setHistory(undo)}
          />
          <ToolbarButton
            icon="arrow.uturn.forward"
            label="Redo"
            keys="⇧⌘Z"
            disabled={history.future.length === 0}
            onClick={() => setHistory(redo)}
          />
        </ToolbarGroup>
        <span className="flex-1" />
        <Toolbar tool={tool} onChange={changeTool} />
        <span className="flex-1" />
        <ToolbarGroup label="Export">
          <ToolbarButton
            icon="doc.on.doc"
            label="Copy"
            keys="⌘C"
            disabled={busy}
            onClick={() => void copy()}
          />
          <ToolbarButton
            icon="square.and.arrow.down"
            label="Save"
            keys="⌘S"
            disabled={busy}
            onClick={() => void save()}
          />
          <ToolbarButton
            icon="ellipsis"
            label="More"
            disabled={busy}
            onClick={() => void openMore()}
          />
        </ToolbarGroup>
        <Button
          variant="primary"
          className="h-9 px-4 font-medium"
          title="Done (⌘↩)"
          disabled={busy}
          onClick={() => void done()}
        >
          Done
        </Button>
      </header>
      <div className="flex min-h-11 shrink-0 flex-wrap items-center justify-center gap-x-4 gap-y-1.5 border-b px-3 pb-2">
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
            look={shownLook}
            onChange={changeLook}
            onError={showMessage}
          />
        )}
        {chosen && (
          <Button
            variant="ghost"
            className="px-2.5"
            title="Delete (⌫)"
            onClick={remove}
          >
            <Icon name="trash" size={13} /> Delete
          </Button>
        )}
        {!kind && tool !== "crop" && (
          <p className="text-xs text-muted-foreground">{HINTS[tool]}</p>
        )}
      </div>
      <div className="flex min-h-0 flex-1">
        <div
          ref={frame}
          className="flex min-w-0 flex-1 overflow-auto bg-canvas p-6"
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
            onError={showMessage}
          />
        </div>
        {tool === "background" && (
          <BackgroundPanel
            document={document}
            image={image}
            scale={scale}
            onHoldZoom={holdZoom}
            onChange={change}
            onAmend={(next) => setHistory((before) => amend(before, next))}
            onError={showMessage}
          />
        )}
      </div>
      <footer className="flex min-h-8 shrink-0 items-center justify-between gap-4 border-t px-3 text-xs text-muted-foreground">
        <div
          role="status"
          className="flex min-w-0 py-1 wrap-anywhere select-text"
        >
          {notice?.kind === "saved" && (
            <SavedPath
              path={notice.path}
              onOpen={() => void showInFinder(notice.path)}
            />
          )}
          {notice?.kind === "message" && notice.text}
          {!notice && sizeOf(document, scale)}
        </div>
        <ZoomControl
          percent={Math.round((zoom / actualSize) * 100)}
          onZoomIn={zoomIn}
          onZoomOut={zoomOut}
          onFit={fitInWindow}
          onActualSize={showActualSize}
        />
      </footer>
    </main>
  );
}

/** A long folder is cut off before the name of the file is. */
function SavedPath({ path, onOpen }: { path: string; onOpen: () => void }) {
  const nameAt = path.lastIndexOf("/") + 1;
  return (
    <>
      <span className="mr-1 shrink-0">Saved to</span>
      <button
        type="button"
        title={`${path}\nShow in Finder`}
        onClick={onOpen}
        className="flex min-w-0 rounded-sm whitespace-pre underline-offset-2 outline-none hover:text-foreground hover:underline focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        <span className="min-w-0 shrink-999 truncate">
          {path.slice(0, nameAt)}
        </span>
        <span className="min-w-0 truncate">{path.slice(nameAt)}</span>
      </button>
    </>
  );
}

/** The size of the picture that leaves the editor, in pixels. */
function sizeOf(document: Document, scale: number): string {
  const frame = frameOf(visibleArea(document), document.background, scale);
  const [width, height] = [frame.width, frame.height].map((side) =>
    Math.round(side * document.outputScale),
  );
  return `${width} × ${height}`;
}

function isTextField(target: EventTarget | null): boolean {
  if (target instanceof HTMLTextAreaElement) return true;
  if (!(target instanceof HTMLInputElement)) return false;
  return target.type !== "range" && target.type !== "color";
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

function lookOf(annotation: Annotation, choices: Choices): Look {
  return {
    color: annotation.color,
    size: annotation.size,
    textStyle:
      annotation.kind === "text" ? annotation.style : choices.textStyle,
    method:
      annotation.kind === "redaction" ? annotation.method : choices.method,
  };
}
