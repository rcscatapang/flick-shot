import {
  useLayoutEffect,
  useRef,
  useState,
  type DragEvent,
  type PointerEvent,
} from "react";

import { TextInput } from "@/components/editor/text-input";
import { SelectedArea } from "@/components/selection/marks";
import {
  areaBetween,
  resizeArea,
  type Area,
  type Handle,
  type Point,
} from "@/lib/area";
import {
  dragAnnotation,
  isWorthKeeping,
  startAnnotation,
} from "@/lib/editor/create";
import {
  addAnnotation,
  moveAnnotation,
  nextId,
  removeAnnotation,
  replaceAnnotation,
  visibleArea,
  wholePixels,
  type Annotation,
  type Document,
} from "@/lib/editor/document";
import { frameOf } from "@/lib/editor/background";
import { drawAnnotations, drawTurned } from "@/lib/editor/draw";
import { drawBackground } from "@/lib/editor/draw-background";
import {
  areaHandles,
  boundsOf,
  handleShift,
  handlesOf,
  isGrabbed,
  isHit,
  moveHandle,
  type HandleName,
} from "@/lib/editor/geometry";
import { loadImage, readAsDataUrl } from "@/lib/editor/images";
import { drawnBy, type EditorTool, type Look } from "@/lib/editor/tools";

type Text = Extract<Annotation, { kind: "text" }>;

/** What the pointer does between a press and its release. */
type Gesture =
  | { kind: "create"; start: Point; annotation: Annotation }
  | { kind: "move"; start: Point; annotation: Annotation }
  /** `offset` is from the point that the handle stands for to the pointer. */
  | {
      kind: "handle";
      name: HandleName;
      annotation: Annotation;
      offset: Point;
    }
  | { kind: "crop"; start: Point }
  | { kind: "cropHandle"; name: Handle; area: Area };

/** How close a click has to be, in points. */
const REACH = 6;

const CURSORS: Record<HandleName, string> = {
  nw: "nwse-resize",
  se: "nwse-resize",
  ne: "nesw-resize",
  sw: "nesw-resize",
  n: "ns-resize",
  s: "ns-resize",
  e: "ew-resize",
  w: "ew-resize",
  from: "move",
  to: "move",
  bend: "move",
};

interface Props {
  document: Document;
  image: HTMLImageElement;
  /** Pixels per point of the capture. */
  scale: number;
  /** Points on the screen for each pixel of the image. */
  zoom: number;
  tool: EditorTool;
  look: Look;
  cropRatio: number | null;
  selected: number | null;
  onSelect: (id: number | null) => void;
  onChange: (document: Document) => void;
  onError: (message: string) => void;
}

export function Stage({
  document,
  image,
  scale,
  zoom,
  tool,
  look,
  cropRatio,
  selected,
  onSelect,
  onChange,
  onError,
}: Props) {
  const surface = useRef<HTMLDivElement>(null);
  const picture = useRef<HTMLCanvasElement>(null);
  const drawing = useRef<HTMLCanvasElement>(null);
  const backdrop = useRef<HTMLCanvasElement>(null);
  const gesture = useRef<Gesture | null>(null);
  // The pointer moves more often than the screen changes, so the newest draft
  // waits here for the next frame.
  const newest = useRef<Document | null>(null);
  const nextFrame = useRef(0);
  const [draft, setDraft] = useState<Document | null>(null);
  const [editing, setEditing] = useState<Text | null>(null);
  const [overMark, setOverMark] = useState(false);

  const cropping = tool === "crop";
  const current = draft ?? document;
  const { crop, size, orientation } = current;
  // While cropping, the whole image shows. A draft never moves the image.
  const view = cropping ? { x: 0, y: 0, ...size } : visibleArea(document);
  const { x: left, y: top, width, height } = view;
  const ratio = window.devicePixelRatio * zoom;
  // The image sits in the frame of its background.
  const frame = frameOf(view, cropping ? null : document.background, scale);
  const framePixels = {
    width: Math.max(Math.round(frame.width * ratio), 1),
    height: Math.max(Math.round(frame.height * ratio), 1),
  };
  const corners = { borderRadius: frame.radius * zoom };
  const pixels = {
    width: Math.max(Math.round(width * ratio), 1),
    height: Math.max(Math.round(height * ratio), 1),
  };

  useLayoutEffect(() => {
    const context = picture.current?.getContext("2d", {
      colorSpace: "display-p3",
    });
    if (!context) return;
    context.setTransform(ratio, 0, 0, ratio, -left * ratio, -top * ratio);
    context.clearRect(left, top, width, height);
    context.imageSmoothingQuality = "high";
    drawTurned(context, image, { x: 0, y: 0, ...size }, orientation);
  }, [image, orientation, size, ratio, left, top, width, height]);

  useLayoutEffect(() => {
    const context = drawing.current?.getContext("2d");
    if (!context) return;
    context.setTransform(ratio, 0, 0, ratio, -left * ratio, -top * ratio);
    context.clearRect(left, top, width, height);
    const shown = editing ? removeAnnotation(current, editing.id) : current;
    drawAnnotations(context, shown, image, scale);
  }, [current, editing, image, scale, ratio, left, top, width, height]);

  useLayoutEffect(() => {
    const context = backdrop.current?.getContext("2d");
    if (!context) return;
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, frame.width, frame.height);
    drawBackground(context, document, image, scale);
    // The size of the frame follows from the document.
  }, [
    document.background,
    document.crop,
    orientation,
    image,
    scale,
    ratio,
    cropping,
  ]);

  function toImage(event: { clientX: number; clientY: number }): Point {
    const box = surface.current?.getBoundingClientRect();
    return {
      x: (event.clientX - (box?.left ?? 0)) / zoom + view.x,
      y: (event.clientY - (box?.top ?? 0)) / zoom + view.y,
    };
  }

  function hitAt(at: Point): Annotation | undefined {
    return document.annotations.findLast((annotation) =>
      isHit(annotation, at, scale, REACH / zoom),
    );
  }

  /** What a press here would move. With Option, a tool always draws. */
  function grabAt(at: Point, draws: boolean): Annotation | undefined {
    const hit = hitAt(at);
    if (!hit || (draws && drawnBy(tool))) return undefined;
    return isGrabbed(hit, tool, hit.id === selected) ? hit : undefined;
  }

  function showDraft(next: Document) {
    newest.current = next;
    if (nextFrame.current !== 0) return;
    nextFrame.current = requestAnimationFrame(() => {
      nextFrame.current = 0;
      setDraft(newest.current);
    });
  }

  /** Returns the newest draft, which may not have been on screen yet. */
  function endGesture(): Document | null {
    const last = newest.current;
    cancelAnimationFrame(nextFrame.current);
    nextFrame.current = 0;
    newest.current = null;
    gesture.current = null;
    setDraft(null);
    return last;
  }

  function press(event: PointerEvent) {
    if (event.button !== 0 || editing) return;
    // Without this, the click would take the focus from the text that it opens.
    event.preventDefault();
    surface.current?.setPointerCapture(event.pointerId);
    const at = toImage(event);
    const grabbed = grabAt(at, event.altKey);
    if (cropping) {
      gesture.current = { kind: "crop", start: at };
    } else if (grabbed) {
      onSelect(grabbed.id);
      gesture.current = { kind: "move", start: at, annotation: grabbed };
    } else if (tool === "select" || tool === "background") {
      onSelect(null);
    } else if (tool === "text") {
      const hit = hitAt(at);
      setEditing(hit?.kind === "text" ? hit : newText(at));
    } else {
      const annotation = startAnnotation(tool, at, look, document);
      if (!annotation) return;
      onSelect(null);
      gesture.current = { kind: "create", start: at, annotation };
      showDraft(addAnnotation(document, annotation));
    }
  }

  function newText(at: Point): Text {
    return {
      id: nextId(document),
      kind: "text",
      color: look.color,
      size: look.size,
      style: look.textStyle,
      text: "",
      area: { ...at, width: 0, height: 0 },
    };
  }

  function move(event: PointerEvent) {
    const active = gesture.current;
    const at = toImage(event);
    if (!active) return setOverMark(grabAt(at, event.altKey) !== undefined);
    const regular = event.shiftKey;
    switch (active.kind) {
      case "create": {
        const { start, annotation } = active;
        active.annotation = dragAnnotation(
          annotation,
          start,
          at,
          document,
          regular,
        );
        return showDraft(addAnnotation(document, active.annotation));
      }
      case "move": {
        const right = at.x - active.start.x;
        const down = at.y - active.start.y;
        const moved = moveAnnotation(active.annotation, ({ x, y }) => ({
          x: x + right,
          y: y + down,
        }));
        return showDraft(replaceAnnotation(document, moved));
      }
      case "handle": {
        const { annotation, name, offset } = active;
        const to = { x: at.x - offset.x, y: at.y - offset.y };
        const changed = moveHandle(annotation, name, to, size, regular, scale);
        return showDraft(replaceAnnotation(document, changed));
      }
      case "crop":
        return setCrop(areaBetween(active.start, at, size, cropRatio));
      case "cropHandle":
        return setCrop(
          resizeArea(active.area, active.name, at, size, cropRatio),
        );
    }
  }

  function setCrop(area: Area) {
    const whole = wholePixels(area, { x: 0, y: 0, ...size });
    showDraft({ ...document, crop: whole });
  }

  function release() {
    const active = gesture.current;
    const last = endGesture();
    if (!active || !last) return;
    const smallest = 3 / zoom;
    if (active.kind === "create") {
      if (!isWorthKeeping(active.annotation, smallest)) return;
      onSelect(active.annotation.id);
    }
    if (active.kind === "crop" || active.kind === "cropHandle") {
      const { width, height } = visibleArea(last);
      if (width < smallest || height < smallest) return;
    }
    onChange(last);
  }

  function finishText(annotation: Text) {
    setEditing(null);
    const exists = document.annotations.some(({ id }) => id === annotation.id);
    if (annotation.text.trim() === "") {
      if (exists) onChange(removeAnnotation(document, annotation.id));
      return;
    }
    const change = exists ? replaceAnnotation : addAnnotation;
    onChange(change(document, annotation));
    onSelect(annotation.id);
  }

  async function drop(event: DragEvent) {
    event.preventDefault();
    const at = toImage(event);
    const file = [...event.dataTransfer.files].find(({ type }) =>
      type.startsWith("image/"),
    );
    if (!file) return onError("Only images can be added.");
    try {
      const source = await readAsDataUrl(file);
      const dropped = await loadImage(source);
      const fit = Math.min(
        view.width / 2 / dropped.naturalWidth,
        view.height / 2 / dropped.naturalHeight,
        1,
      );
      const area = {
        width: dropped.naturalWidth * fit,
        height: dropped.naturalHeight * fit,
        x: at.x - (dropped.naturalWidth * fit) / 2,
        y: at.y - (dropped.naturalHeight * fit) / 2,
      };
      const id = nextId(document);
      const annotation: Annotation = {
        id,
        kind: "image",
        color: look.color,
        size: look.size,
        area,
        source,
        orientation: { turns: 0, flipped: false },
      };
      onChange(addAnnotation(document, annotation));
      onSelect(id);
    } catch {
      onError("This image could not be read.");
    }
  }

  const chosen = cropping
    ? undefined
    : current.annotations.find(({ id }) => id === selected);
  const cropArea = crop ?? { x: 0, y: 0, ...size };
  let handles: { name: HandleName; at: Point }[] = [];
  if (cropping) handles = areaHandles(cropArea);
  else if (chosen && !editing) handles = handlesOf(chosen, scale);

  function pressHandle(event: PointerEvent, name: HandleName, on: Point) {
    // The press goes on to the stage, where the tool draws.
    if (event.altKey && drawnBy(tool)) return;
    event.stopPropagation();
    surface.current?.setPointerCapture(event.pointerId);
    if (cropping) {
      gesture.current = {
        kind: "cropHandle",
        name: name as Handle,
        area: cropArea,
      };
    } else if (chosen) {
      const at = toImage(event);
      const offset = { x: at.x - on.x, y: at.y - on.y };
      gesture.current = { kind: "handle", name, annotation: chosen, offset };
    }
  }

  /** From image pixels to points on the stage. */
  function onStage(area: Area): Area {
    return {
      x: (area.x - view.x) * zoom,
      y: (area.y - view.y) * zoom,
      width: area.width * zoom,
      height: area.height * zoom,
    };
  }

  let cursor = tool === "select" ? "default" : "crosshair";
  if (overMark && !cropping) cursor = "move";
  const outline = chosen && !editing && onStage(boundsOf(chosen, scale));

  /** Where a handle shows, in points on the stage. */
  function placeOf(name: HandleName, at: Point): { left: number; top: number } {
    const shift = outline ? handleShift(name, outline) : { x: 0, y: 0 };
    return {
      left: (at.x - view.x) * zoom + shift.x,
      top: (at.y - view.y) * zoom + shift.y,
    };
  }

  return (
    <div
      className="relative m-auto shrink-0"
      style={{ width: frame.width * zoom, height: frame.height * zoom }}
    >
      {document.background && !cropping && (
        <canvas
          ref={backdrop}
          {...framePixels}
          className="absolute inset-0 size-full"
        />
      )}
      <div
        ref={surface}
        className="absolute touch-none select-none"
        style={{
          left: frame.image.x * zoom,
          top: frame.image.y * zoom,
          width: width * zoom,
          height: height * zoom,
          cursor,
        }}
        onPointerDown={press}
        onPointerMove={move}
        onPointerUp={release}
        onPointerCancel={endGesture}
        onDoubleClick={(event) => {
          const hit = hitAt(toImage(event));
          if (tool === "select" && hit?.kind === "text") setEditing(hit);
        }}
        onDragOver={(event) => event.preventDefault()}
        onDrop={(event) => void drop(event)}
      >
        <canvas
          ref={picture}
          {...pixels}
          className="absolute inset-0 size-full"
          style={corners}
        />
        <canvas
          ref={drawing}
          {...pixels}
          className="absolute inset-0 size-full"
          style={corners}
        />
        {cropping && (
          <div className="pointer-events-none absolute inset-0 overflow-hidden">
            <SelectedArea area={onStage(cropArea)} />
          </div>
        )}
        {outline && (
          <div
            className="pointer-events-none absolute outline outline-primary"
            style={{
              left: outline.x,
              top: outline.y,
              width: outline.width,
              height: outline.height,
            }}
          />
        )}
        {handles.map(({ name, at }) => (
          <div
            key={name}
            onPointerDown={(event) => pressHandle(event, name, at)}
            className="absolute -m-1.5 size-3 rounded-full border-2 border-white bg-primary shadow-sm"
            style={{ ...placeOf(name, at), cursor: CURSORS[name] }}
          />
        ))}
        {editing && (
          <TextInput
            key={editing.id}
            annotation={editing}
            document={document}
            scale={scale}
            zoom={zoom}
            onDone={finishText}
          />
        )}
      </div>
    </div>
  );
}
