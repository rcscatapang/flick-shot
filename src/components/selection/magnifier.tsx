import { useEffect, useRef } from "react";

import type { Point } from "@/lib/area";

const PIXELS = 17;
const ZOOM = 7;
const SIZE = PIXELS * ZOOM;
const GAP = 20;

interface Props {
  picture: ImageBitmap;
  pointer: Point;
  /** Pixels per point. */
  scale: number;
}

/** The pixels around the pointer, enlarged. */
export function Magnifier({ picture, pointer, scale }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const context = canvas.current?.getContext("2d");
    if (!context) return;
    const left = Math.floor(pointer.x * scale) - (PIXELS - 1) / 2;
    const top = Math.floor(pointer.y * scale) - (PIXELS - 1) / 2;
    context.imageSmoothingEnabled = false;
    context.clearRect(0, 0, SIZE, SIZE);
    context.drawImage(picture, left, top, PIXELS, PIXELS, 0, 0, SIZE, SIZE);
    context.strokeStyle = "white";
    context.lineWidth = 1;
    const middle = ((PIXELS - 1) / 2) * ZOOM;
    context.strokeRect(middle - 0.5, middle - 0.5, ZOOM + 1, ZOOM + 1);
  }, [picture, pointer, scale]);

  const fitsRight = pointer.x + GAP + SIZE < window.innerWidth;
  const fitsBelow = pointer.y + GAP + SIZE < window.innerHeight;
  return (
    <canvas
      ref={canvas}
      width={SIZE}
      height={SIZE}
      className="pointer-events-none absolute rounded-full border-2 border-white bg-black shadow-lg"
      style={{
        left: fitsRight ? pointer.x + GAP : pointer.x - GAP - SIZE,
        top: fitsBelow ? pointer.y + GAP : pointer.y - GAP - SIZE,
      }}
    />
  );
}
