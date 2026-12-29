import {
  useEffect,
  useEffectEvent,
  useRef,
  type PointerEvent,
  type WheelEvent,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import { ARROWS } from "@/lib/keys";

/** How much one unit of scrolling changes the size. */
const SCROLL_SPEED = 0.004;

/** Takes the input for a pin. Rust draws the picture below this page. */
export default function PinPage() {
  const scrolled = useRef(0);
  const corner = useRef<{ x: number; width: number } | null>(null);
  const wantedWidth = useRef<number | null>(null);

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const arrow = ARROWS[event.key];
    if (arrow) {
      const distance = event.shiftKey ? 10 : 1;
      const [right, down] = arrow;
      void invoke("move_pin", {
        right: right * distance,
        down: down * distance,
      });
    } else if (event.key === "Escape" || (event.metaKey && event.key === "w")) {
      void invoke("close_pin");
    } else if (event.metaKey && event.key === "c") {
      void invoke("copy_pin");
    } else if (event.key === "+" || event.key === "=") {
      void invoke("resize_pin", { factor: 1.1, anchor: "center" });
    } else if (event.key === "-") {
      void invoke("resize_pin", { factor: 1 / 1.1, anchor: "center" });
    } else {
      return;
    }
    event.preventDefault();
  });
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // One change of size for each frame, however many events arrive.
  function scroll(event: WheelEvent) {
    const waiting = scrolled.current !== 0;
    scrolled.current += event.deltaY;
    if (waiting) return;
    requestAnimationFrame(() => {
      const factor = Math.exp(-scrolled.current * SCROLL_SPEED);
      scrolled.current = 0;
      void invoke("resize_pin", { factor, anchor: "center" });
    });
  }

  function startResize(event: PointerEvent) {
    event.stopPropagation();
    event.currentTarget.setPointerCapture(event.pointerId);
    corner.current = { x: event.screenX, width: window.innerWidth };
  }

  function resize(event: PointerEvent) {
    const start = corner.current;
    if (!start) return;
    const waiting = wantedWidth.current !== null;
    wantedWidth.current = start.width + event.screenX - start.x;
    if (waiting) return;
    requestAnimationFrame(() => {
      const width = wantedWidth.current;
      wantedWidth.current = null;
      void invoke("resize_pin", { width, anchor: "topLeft" });
    });
  }

  return (
    <main
      className="relative h-screen ring-1 ring-black/20 ring-inset dark:ring-white/20"
      onWheel={scroll}
      onContextMenu={(event) => {
        event.preventDefault();
        void invoke("open_pin_menu");
      }}
      onPointerDown={(event) => {
        if (event.button === 0) void getCurrentWebviewWindow().startDragging();
      }}
    >
      <div
        aria-hidden
        className="absolute right-0 bottom-0 size-4 cursor-nwse-resize"
        onPointerDown={startResize}
        onPointerMove={resize}
        onPointerUp={() => (corner.current = null)}
      />
    </main>
  );
}
