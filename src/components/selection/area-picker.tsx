import {
  useEffect,
  useEffectEvent,
  useRef,
  useState,
  type PointerEvent,
} from "react";

import {
  Crosshair,
  SelectedArea,
  SizeLabel,
} from "@/components/selection/marks";
import { Magnifier } from "@/components/selection/magnifier";
import { useFrozenPicture } from "@/hooks/use-frozen-picture";
import {
  draggedArea,
  dragTo,
  type Area,
  type Drag,
  type Point,
} from "@/lib/area";
import { displaySize } from "@/lib/selection";

/** In points. A smaller drag is a click that slipped. */
const MIN_SIZE = 4;

interface Props {
  scale: number;
  pointer: Point | null;
  ratio?: number | null;
  /** Always shows the crosshair and the magnifier, not only with Command. */
  guides: boolean;
  onPick: (area: Area) => void;
}

/**
 * A person drags once, and letting go picks the area. Space moves the area
 * during the drag.
 */
export function AreaPicker({
  scale,
  pointer: first,
  ratio,
  guides,
  onPick,
}: Props) {
  const [drag, setDrag] = useState<Drag>({
    kind: "hover",
    pointer: first,
  });
  const [command, setCommand] = useState(false);
  const space = useRef(false);
  const { pointer } = drag;
  const dragging = drag.kind !== "hover";
  const precise = guides || command;
  // Each display has its own page, and only the one with the pointer needs it.
  const picture = useFrozenPicture(precise && pointer !== null);
  const area = draggedArea(drag, displaySize(), ratio);

  function begin(event: PointerEvent) {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    const at = { x: event.clientX, y: event.clientY };
    space.current = false;
    setDrag({ kind: "resize", start: at, pointer: at });
  }

  function move(event: PointerEvent) {
    const to = { x: event.clientX, y: event.clientY };
    const keepsSize = space.current;
    setCommand(event.metaKey);
    setDrag((before) => dragTo(before, to, keepsSize, displaySize(), ratio));
  }

  function end() {
    if (area && area.width >= MIN_SIZE && area.height >= MIN_SIZE) onPick(area);
    else setDrag({ kind: "hover", pointer });
  }

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    setCommand(event.metaKey);
    if (event.code !== "Space" || !dragging) return;
    event.preventDefault();
    space.current = event.type === "keydown";
  });
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKey);
    };
  }, []);

  return (
    <div
      className="absolute inset-0 cursor-crosshair"
      onPointerDown={begin}
      onPointerMove={move}
      onPointerUp={end}
      onPointerLeave={() =>
        !dragging && setDrag({ kind: "hover", pointer: null })
      }
    >
      {area ? (
        <SelectedArea area={area}>
          <SizeLabel area={area} scale={scale} />
        </SelectedArea>
      ) : (
        <div className="absolute inset-0 bg-black/20" />
      )}
      {precise && pointer && !dragging && <Crosshair pointer={pointer} />}
      {precise && pointer && picture && (
        <Magnifier picture={picture} pointer={pointer} scale={scale} />
      )}
    </div>
  );
}
