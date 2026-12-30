import type { CSSProperties, ReactNode } from "react";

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

/** Goes below the area, or into it at the edge of the display or `atTop`. */
export function AreaLabel({
  area,
  atTop = false,
  children,
}: {
  area: Area;
  atTop?: boolean;
  children: ReactNode;
}) {
  const fitsBelow = area.y + area.height + 32 < window.innerHeight;
  const fitsRight = area.x + 110 < window.innerWidth;
  let place: CSSProperties = { bottom: 8 };
  if (atTop) place = { top: 8 };
  else if (fitsBelow) place = { top: "calc(100% + 8px)" };
  return (
    <div
      className="glass absolute flex h-6 items-center rounded-full px-1 text-xs whitespace-nowrap tabular-nums"
      onPointerDown={(event) => event.stopPropagation()}
      style={{
        ...place,
        ...(fitsRight ? { left: 0 } : { right: 0 }),
      }}
    >
      {children}
    </div>
  );
}

export function SizeLabel({ area, scale }: { area: Area; scale: number }) {
  return (
    <AreaLabel area={area}>
      <span className="px-1.5">
        {Math.round(area.width * scale)} × {Math.round(area.height * scale)}
      </span>
    </AreaLabel>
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
