import { useState } from "react";

import { AreaLabel } from "@/components/selection/marks";
import { resizeTo, type Area, type Size } from "@/lib/area";
import { displaySize } from "@/lib/selection";

interface Props {
  area: Area;
  scale: number;
  ratio: number | null;
  labelAtTop: boolean;
  onChange: (area: Area) => void;
}

/** The size of the area in pixels, which a person can type over. */
export function SizeFields({
  area,
  scale,
  ratio,
  labelAtTop,
  onChange,
}: Props) {
  function setWidth(width: number) {
    const height = ratio ? width / ratio : area.height;
    resize({ width, height });
  }

  function setHeight(height: number) {
    const width = ratio ? height * ratio : area.width;
    resize({ width, height });
  }

  function resize(size: Size) {
    onChange(resizeTo(area, size, displaySize(), ratio !== null));
  }

  return (
    <AreaLabel area={area} atTop={labelAtTop}>
      <PixelField
        label="Width"
        value={Math.round(area.width * scale)}
        onChange={(pixels) => setWidth(pixels / scale)}
      />
      ×
      <PixelField
        label="Height"
        value={Math.round(area.height * scale)}
        onChange={(pixels) => setHeight(pixels / scale)}
      />
    </AreaLabel>
  );
}

interface PixelFieldProps {
  label: string;
  value: number;
  onChange: (pixels: number) => void;
}

/** Applies on Enter or when it loses focus, so that a half-typed number does not. */
function PixelField({ label, value, onChange }: PixelFieldProps) {
  const [text, setText] = useState<string | null>(null);
  const shown = text ?? String(value);

  function apply() {
    const pixels = Number(text);
    if (text !== null && pixels >= 1) onChange(pixels);
    setText(null);
  }

  return (
    <input
      aria-label={label}
      inputMode="numeric"
      // More pixels than any display has on a side.
      maxLength={5}
      value={shown}
      style={{ width: `calc(${Math.max(shown.length, 2)}ch + 12px)` }}
      onFocus={(event) => event.target.select()}
      onChange={(event) => setText(event.target.value.replace(/\D/g, ""))}
      onBlur={apply}
      onKeyDown={(event) => {
        // The next Enter captures the area.
        if (event.key === "Enter") event.currentTarget.blur();
      }}
      className="h-5 rounded-full bg-transparent text-center outline-none hover:bg-fill focus:bg-fill-strong"
    />
  );
}
