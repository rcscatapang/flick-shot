import { FlipHorizontal2, RotateCw } from "lucide-react";

import { Button } from "@/components/button";
import { areaBetween, type Area, type Size } from "@/lib/area";
import {
  flip,
  rotate,
  visibleArea,
  wholePixels,
  type Document,
} from "@/lib/editor/document";

const RATIOS = { "1:1": 1, "4:3": 4 / 3, "3:2": 3 / 2, "16:9": 16 / 9, "9:16": 9 / 16 };

/** An export is at most this wide or high. */
const LARGEST = 16000;

interface Props {
  document: Document;
  ratio: number | null;
  onRatio: (ratio: number | null) => void;
  onChange: (document: Document) => void;
}

export function CropOptions({ document, ratio, onRatio, onChange }: Props) {
  const visible = visibleArea(document);
  const output = {
    width: Math.round(visible.width * document.outputScale),
    height: Math.round(visible.height * document.outputScale),
  };

  function setRatio(next: number | null) {
    onRatio(next);
    if (next) onChange({ ...document, crop: largestInside(visible, next, document.size) });
  }

  function setScale(outputScale: number) {
    const most = LARGEST / Math.max(visible.width, visible.height);
    if (!(outputScale > 0)) return;
    onChange({ ...document, outputScale: Math.min(outputScale, most) });
  }

  return (
    <div className="flex items-center gap-3 text-xs">
      <select
        aria-label="Aspect ratio"
        value={ratio ?? "free"}
        onChange={(event) =>
          setRatio(event.target.value === "free" ? null : Number(event.target.value))
        }
        className="h-7 rounded-md border border-input bg-background px-2 outline-none focus-visible:ring-2 focus-visible:ring-ring"
      >
        <option value="free">Any ratio</option>
        {Object.entries(RATIOS).map(([name, value]) => (
          <option key={name} value={value}>
            {name}
          </option>
        ))}
      </select>
      <Button
        aria-label="Turn clockwise"
        title="Turn clockwise"
        className="w-7 px-0"
        onClick={() => onChange(rotate(document))}
      >
        <RotateCw />
      </Button>
      <Button
        aria-label="Mirror"
        title="Mirror"
        className="w-7 px-0"
        onClick={() => onChange(flip(document))}
      >
        <FlipHorizontal2 />
      </Button>
      <span className="flex items-center gap-1.5 text-muted-foreground">
        Export
        <NumberField
          label="Width"
          value={output.width}
          onChange={(width) => setScale(width / visible.width)}
        />
        ×
        <NumberField
          label="Height"
          value={output.height}
          onChange={(height) => setScale(height / visible.height)}
        />
        <NumberField
          label="Percent"
          value={Math.round(document.outputScale * 100)}
          onChange={(percent) => setScale(percent / 100)}
        />
        %
      </span>
      <Button
        variant="ghost"
        disabled={!document.crop && document.outputScale === 1}
        onClick={() => {
          onRatio(null);
          onChange({ ...document, crop: null, outputScale: 1 });
        }}
      >
        Reset
      </Button>
    </div>
  );
}

/** The largest area with this ratio in the middle of `area`. */
function largestInside(area: Area, ratio: number, size: Size): Area {
  const width = Math.min(area.width, area.height * ratio);
  const height = width / ratio;
  const corner = {
    x: area.x + (area.width - width) / 2,
    y: area.y + (area.height - height) / 2,
  };
  const end = { x: corner.x + width, y: corner.y + height };
  return wholePixels(areaBetween(corner, end, size), { x: 0, y: 0, ...size });
}

interface NumberFieldProps {
  label: string;
  value: number;
  onChange: (value: number) => void;
}

/** Applies the number on Enter or when the person leaves the field. */
function NumberField({ label, value, onChange }: NumberFieldProps) {
  return (
    <input
      // A new value from outside replaces what is in the field.
      key={value}
      type="number"
      min={1}
      aria-label={label}
      defaultValue={value}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
      onBlur={(event) => {
        const next = event.target.valueAsNumber;
        if (next !== value) onChange(next);
      }}
      className="h-7 w-16 rounded-md border border-input bg-background px-2 text-foreground tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-ring"
    />
  );
}
