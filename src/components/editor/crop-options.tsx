import { Button } from "@/components/button";
import { Icon } from "@/components/icon";
import { Select } from "@/components/select";
import { areaBetween, type Area, type Size } from "@/lib/area";
import { frameOf, RATIOS } from "@/lib/editor/background";
import {
  flip,
  rotate,
  visibleArea,
  wholePixels,
  type Document,
} from "@/lib/editor/document";

interface Props {
  document: Document;
  /** Pixels per point of the capture. */
  scale: number;
  ratio: number | null;
  onRatio: (ratio: number | null) => void;
  onChange: (document: Document) => void;
}

export function CropOptions({
  document,
  scale,
  ratio,
  onRatio,
  onChange,
}: Props) {
  const visible = visibleArea(document);
  const frame = frameOf(visible, document.background, scale);
  const output = {
    width: Math.round(frame.width * document.outputScale),
    height: Math.round(frame.height * document.outputScale),
  };

  function setRatio(next: number | null) {
    onRatio(next);
    if (next)
      onChange({
        ...document,
        crop: largestInside(visible, next, document.size),
      });
  }

  /** A larger picture would have no more detail. */
  function setScale(outputScale: number) {
    if (!(outputScale > 0)) return;
    onChange({ ...document, outputScale: Math.min(outputScale, 1) });
  }

  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
      <Select
        aria-label="Aspect ratio"
        value={ratio ?? "free"}
        onChange={(event) =>
          setRatio(
            event.target.value === "free" ? null : Number(event.target.value),
          )
        }
      >
        <option value="free">Any ratio</option>
        {Object.entries(RATIOS).map(([name, value]) => (
          <option key={name} value={value}>
            {name}
          </option>
        ))}
      </Select>
      <Button
        aria-label="Turn clockwise"
        title="Turn clockwise"
        className="w-7 px-0"
        onClick={() => onChange(rotate(document))}
      >
        <Icon name="rotate.right" />
      </Button>
      <Button
        aria-label="Mirror"
        title="Mirror"
        className="w-7 px-0"
        onClick={() => onChange(flip(document))}
      >
        <Icon
          name="arrow.left.and.right.righttriangle.left.righttriangle.right"
          size={12}
        />
      </Button>
      <span className="flex items-center gap-1.5 text-muted-foreground">
        Export
        <NumberField
          label="Width"
          value={output.width}
          onChange={(width) => setScale(width / frame.width)}
        />
        ×
        <NumberField
          label="Height"
          value={output.height}
          onChange={(height) => setScale(height / frame.height)}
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
        // If the number is refused, no new value comes to replace it.
        event.target.value = String(value);
        if (next !== value) onChange(next);
      }}
      className="h-7 w-15 [appearance:textfield] rounded-full bg-fill text-center text-foreground tabular-nums outline-none focus-visible:ring-3 focus-visible:ring-ring/50 [&::-webkit-inner-spin-button]:appearance-none"
    />
  );
}
