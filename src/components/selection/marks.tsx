import type { ReactNode } from "react";

import type { Area, Point } from "@/lib/area";

/** Darkens everything outside the area. */
export function SelectedArea({
  area,
  children,
}: {
  area: Area;
  children?: ReactNode;
}) {
  return (
    <div
      className="absolute shadow-[0_0_0_100vmax_rgb(0_0_0/0.35)] outline outline-white"
      style={{
        left: area.x,
        top: area.y,
        width: area.width,
        height: area.height,
      }}
    >
      {children}
    </div>
  );
}

export function SizeLabel({ area, scale }: { area: Area; scale: number }) {
  const fitsBelow = area.y + area.height + 32 < window.innerHeight;
  const fitsRight = area.x + 110 < window.innerWidth;
  return (
    <span
      className="absolute rounded-full bg-black/70 px-2 py-1 text-xs whitespace-nowrap text-white tabular-nums"
      style={{
        ...(fitsBelow ? { top: "calc(100% + 8px)" } : { bottom: 8 }),
        ...(fitsRight ? { left: 0 } : { right: 0 }),
      }}
    >
      {Math.round(area.width * scale)} × {Math.round(area.height * scale)}
    </span>
  );
}

export function Crosshair({ pointer }: { pointer: Point }) {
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
