import { useState } from "react";

import { SelectedArea } from "@/components/selection/marks";
import { contains, type Point } from "@/lib/area";
import type { WindowArea } from "@/lib/selection";

interface Props {
  windows: WindowArea[];
  pointer: Point | null;
  /** Whether a window keeps its shadow. Option does the opposite. */
  shadow: boolean;
  onPick: (id: number, shadow: boolean) => void;
}

/** Highlights the window below the pointer. */
export function WindowPicker({
  windows,
  pointer: first,
  shadow,
  onPick,
}: Props) {
  const [pointer, setPointer] = useState(first);
  const below = pointer && windows.find(({ area }) => contains(area, pointer));

  return (
    <div
      data-picker
      className="absolute inset-0 cursor-pointer"
      onPointerMove={(event) =>
        setPointer({ x: event.clientX, y: event.clientY })
      }
      onPointerLeave={() => setPointer(null)}
      onPointerUp={(event) =>
        event.button === 0 && below && onPick(below.id, shadow !== event.altKey)
      }
    >
      {below ? (
        <SelectedArea area={below.area}>
          <div className="size-full bg-primary/25" />
        </SelectedArea>
      ) : (
        <div className="absolute inset-0 bg-black/20" />
      )}
    </div>
  );
}
