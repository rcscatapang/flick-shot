import { useState, type PointerEvent } from "react";

import {
  Crosshair,
  SelectedArea,
  SizeLabel,
} from "@/components/selection/marks";
import { Magnifier } from "@/components/selection/magnifier";
import { useFrozenPicture } from "@/hooks/use-frozen-picture";
import { areaBetween, type Area, type Point } from "@/lib/area";
import { displaySize } from "@/lib/selection";

/** In points. A smaller drag is a click that slipped. */
const MIN_SIZE = 4;

interface Props {
  scale: number;
  pointer: Point | null;
  ratio?: number | null;
  onPick: (area: Area) => void;
}

/** A person drags once, and letting go picks the area. */
export function AreaPicker({ scale, pointer: first, ratio, onPick }: Props) {
  const [pointer, setPointer] = useState(first);
  const [start, setStart] = useState<Point | null>(null);
  // Each display has its own page, and only one of them needs its picture.
  const [entered, setEntered] = useState(first !== null);
  const picture = useFrozenPicture(entered);
  const area =
    start && pointer && areaBetween(start, pointer, displaySize(), ratio);

  function begin(event: PointerEvent) {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    setStart({ x: event.clientX, y: event.clientY });
  }

  function end() {
    if (area && area.width >= MIN_SIZE && area.height >= MIN_SIZE) onPick(area);
    else setStart(null);
  }

  return (
    <div
      className="absolute inset-0 cursor-crosshair"
      onPointerEnter={() => setEntered(true)}
      onPointerDown={begin}
      onPointerMove={(event) =>
        setPointer({ x: event.clientX, y: event.clientY })
      }
      onPointerUp={end}
      onPointerLeave={() => !start && setPointer(null)}
    >
      {area ? (
        <SelectedArea area={area}>
          <SizeLabel area={area} scale={scale} />
        </SelectedArea>
      ) : (
        <div className="absolute inset-0 bg-black/20" />
      )}
      {pointer && !start && <Crosshair pointer={pointer} />}
      {pointer && picture && (
        <Magnifier picture={picture} pointer={pointer} scale={scale} />
      )}
    </div>
  );
}
