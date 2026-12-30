import type { PointerEvent } from "react";

import { SelectedArea } from "@/components/selection/marks";
import { SizeFields } from "@/components/selection/size-fields";
import {
  HANDLES,
  moveArea,
  resizeArea,
  type Area,
  type Handle,
  type Point,
} from "@/lib/area";
import { displaySize } from "@/lib/selection";

const POSITION: Record<Handle, string> = {
  nw: "top-0 left-0 cursor-nwse-resize",
  n: "top-0 left-1/2 cursor-ns-resize",
  ne: "top-0 left-full cursor-nesw-resize",
  e: "top-1/2 left-full cursor-ew-resize",
  se: "top-full left-full cursor-nwse-resize",
  s: "top-full left-1/2 cursor-ns-resize",
  sw: "top-full left-0 cursor-nesw-resize",
  w: "top-1/2 left-0 cursor-ew-resize",
};

interface Props {
  area: Area;
  scale: number;
  ratio: number | null;
  /** Something else is below the area, so its size goes inside. */
  labelAtTop: boolean;
  onChange: (area: Area) => void;
}

/** An area that can be moved and resized before it is captured. */
export function AreaEditor({
  area,
  scale,
  ratio,
  labelAtTop,
  onChange,
}: Props) {
  function move(from: Point, to: Point) {
    const by = { x: to.x - from.x, y: to.y - from.y };
    onChange(moveArea(area, by, displaySize()));
  }

  return (
    <SelectedArea area={area}>
      <div
        className="size-full cursor-move"
        onPointerDown={(event) => drag(event, move)}
      />
      <SizeFields
        area={area}
        scale={scale}
        ratio={ratio}
        labelAtTop={labelAtTop}
        onChange={onChange}
      />
      {HANDLES.map((handle) => (
        <div
          key={handle}
          className={`absolute size-3 -translate-1/2 rounded-full border border-black/30 bg-white ${POSITION[handle]}`}
          onPointerDown={(event) =>
            drag(event, (_, to) =>
              onChange(resizeArea(area, handle, to, displaySize(), ratio)),
            )
          }
        />
      ))}
    </SelectedArea>
  );
}

/** Reports the pointer's start and current place until it is let go. */
function drag(event: PointerEvent, onMove: (from: Point, to: Point) => void) {
  if (event.button !== 0) return;
  event.stopPropagation();
  const from = { x: event.clientX, y: event.clientY };
  const drag = new AbortController();
  window.addEventListener(
    "pointermove",
    (move) => onMove(from, { x: move.clientX, y: move.clientY }),
    drag,
  );
  window.addEventListener("pointerup", () => drag.abort(), drag);
}
