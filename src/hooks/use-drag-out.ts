import { useRef, type PointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";

import type { Point } from "@/lib/area";

/** How far the pointer moves before a press becomes a drag. */
const DISTANCE = 4;

interface Handlers {
  /** Another app took the capture. */
  onUsed?: () => void;
  onDragging?: (dragging: boolean) => void;
  onError: (message: string) => void;
}

/** Lets a person drag the capture into another app as a file. */
export function useDragOut(id: number, handlers: Handlers) {
  const { onUsed, onDragging, onError } = handlers;
  const press = useRef<Point | null>(null);

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    press.current = { x: event.clientX, y: event.clientY };
  }

  async function onPointerMove(event: PointerEvent) {
    const start = press.current;
    if (!start) return;
    const moved = Math.hypot(event.clientX - start.x, event.clientY - start.y);
    if (moved < DISTANCE) return;
    press.current = null;
    onDragging?.(true);
    try {
      if (await invoke<boolean>("drag_capture", { id })) onUsed?.();
    } catch (reason) {
      onError(String(reason));
    } finally {
      onDragging?.(false);
    }
  }

  return {
    onPointerDown,
    onPointerMove: (event: PointerEvent) => void onPointerMove(event),
    onPointerUp: () => (press.current = null),
  };
}
