import {
  useEffect,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { flushSync } from "react-dom";
import { invoke } from "@tauri-apps/api/core";

import { Magnifier } from "@/components/magnifier";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { areaBetween, type Area, type Point } from "@/lib/area";
import { nextPaint } from "@/lib/next-paint";

interface Session {
  /** Pixels per point. */
  scale: number;
  pointer: Point | null;
}

export default function SelectionPage() {
  const [session, setSession] = useState<Session | null>(null);

  useTauriEvent<Session>("selection-started", setSession);
  useEffect(() => {
    void invoke<Session | null>("current_selection").then((current) =>
      setSession((started) => started ?? current),
    );
  }, []);

  /** The panel keeps its last frame, so it must be blank before it hides. */
  async function finish(command: string, args?: Record<string, unknown>) {
    flushSync(() => setSession(null));
    await nextPaint();
    await invoke(command, args);
  }

  return (
    session && (
      <SelectionLayer
        session={session}
        onCapture={(area) => void finish("capture_area", { area })}
        onCancel={() => void finish("cancel_selection")}
      />
    )
  );
}

interface LayerProps {
  session: Session;
  onCapture: (area: Area) => void;
  onCancel: () => void;
}

function SelectionLayer({ session, onCapture, onCancel }: LayerProps) {
  const [pointer, setPointer] = useState(session.pointer);
  const [start, setStart] = useState<Point | null>(null);
  const picture = useFrozenPicture();
  const area = start && pointer && areaBetween(start, pointer);

  useEffect(() => {
    function cancelOnEscape(event: KeyboardEvent) {
      if (event.key === "Escape") onCancel();
    }
    window.addEventListener("keydown", cancelOnEscape);
    return () => window.removeEventListener("keydown", cancelOnEscape);
  }, [onCancel]);

  function begin(event: ReactPointerEvent) {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    setStart({ x: event.clientX, y: event.clientY });
  }

  function end() {
    if (area && area.width > 0 && area.height > 0) onCapture(area);
    else setStart(null);
  }

  return (
    <div
      className="fixed inset-0 cursor-crosshair overflow-hidden select-none"
      onPointerDown={begin}
      onPointerMove={(event) =>
        setPointer({ x: event.clientX, y: event.clientY })
      }
      onPointerUp={end}
      onPointerLeave={() => !start && setPointer(null)}
      onContextMenu={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      {area ? (
        <SelectedArea area={area} scale={session.scale} />
      ) : (
        <div className="absolute inset-0 bg-black/20" />
      )}
      {pointer && !start && <Crosshair pointer={pointer} />}
      {pointer && picture && (
        <Magnifier picture={picture} pointer={pointer} scale={session.scale} />
      )}
    </div>
  );
}

function SelectedArea({ area, scale }: { area: Area; scale: number }) {
  const labelBelow = area.y + area.height + 32 < window.innerHeight;
  return (
    <div
      className="absolute outline outline-white shadow-[0_0_0_100vmax_rgb(0_0_0/0.35)]"
      style={{
        left: area.x,
        top: area.y,
        width: area.width,
        height: area.height,
      }}
    >
      <span
        className="absolute left-0 rounded bg-black/70 px-1.5 py-0.5 text-xs whitespace-nowrap text-white tabular-nums"
        style={labelBelow ? { top: "calc(100% + 8px)" } : { bottom: 8 }}
      >
        {Math.round(area.width * scale)} × {Math.round(area.height * scale)}
      </span>
    </div>
  );
}

function Crosshair({ pointer }: { pointer: Point }) {
  return (
    <>
      <div
        className="pointer-events-none absolute inset-y-0 w-px bg-white/80 mix-blend-difference"
        style={{ left: pointer.x }}
      />
      <div
        className="pointer-events-none absolute inset-x-0 h-px bg-white/80 mix-blend-difference"
        style={{ top: pointer.y }}
      />
    </>
  );
}

/** Loads after the selection is on screen, because it is large. */
function useFrozenPicture() {
  const [picture, setPicture] = useState<ImageBitmap | null>(null);

  useEffect(() => {
    let closed = false;
    invoke<ArrayBuffer>("frozen_picture")
      .then((bytes) => createImageBitmap(new Blob([bytes])))
      .then((bitmap) => (closed ? bitmap.close() : setPicture(bitmap)))
      .catch((error: unknown) => console.error(error));
    return () => {
      closed = true;
    };
  }, []);
  useEffect(() => () => picture?.close(), [picture]);

  return picture;
}
