import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { Button } from "@/components/button";
import { Icon } from "@/components/icon";
import { Options } from "@/components/options";
import { cn } from "@/lib/utils";
import type { Kind } from "@/lib/editor/document";
import {
  COLORS,
  hasColor,
  hasSize,
  saveColors,
  savedColors,
  type Look,
} from "@/lib/editor/tools";

/** The most colors that the list keeps. */
const MAX_SAVED = 8;

/** The dot of each size, in points. */
const SIZES = [
  { size: 1, label: "Extra small", dot: 4 },
  { size: 2, label: "Small", dot: 6 },
  { size: 3, label: "Medium", dot: 9 },
  { size: 4, label: "Large", dot: 12 },
  { size: 5, label: "Extra large", dot: 16 },
];

interface Props {
  /** What the options are for. */
  kind: Kind;
  look: Look;
  onChange: (changes: Partial<Look>) => void;
  onError: (message: string) => void;
}

export function LookOptions({ kind, look, onChange, onError }: Props) {
  const [saved, setSaved] = useState(savedColors);

  async function pick() {
    try {
      const color = await invoke<string | null>("pick_color");
      if (!color) return;
      onChange({ color });
      if (COLORS.includes(color) || saved.includes(color)) return;
      const colors = [color, ...saved].slice(0, MAX_SAVED);
      setSaved(colors);
      saveColors(colors);
    } catch (reason) {
      onError(String(reason));
    }
  }

  function forget(color: string) {
    const colors = saved.filter((other) => other !== color);
    setSaved(colors);
    saveColors(colors);
  }

  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5">
      {kind === "text" && (
        <Options
          label="Text style"
          value={look.textStyle}
          options={{ plain: "Plain", outlined: "Outlined", label: "Label" }}
          onChange={(textStyle) => onChange({ textStyle })}
        />
      )}
      {kind === "redaction" && (
        <Options
          label="Redaction"
          value={look.method}
          options={{ solid: "Solid", pixelate: "Pixelate", blur: "Blur" }}
          onChange={(method) => onChange({ method })}
        />
      )}
      {hasColor(kind, look.method) && (
        <div
          role="group"
          aria-label="Color"
          className="flex flex-wrap items-center gap-1.5"
        >
          {COLORS.map((color) => (
            <Swatch
              key={color}
              color={color}
              chosen={color === look.color}
              onClick={() => onChange({ color })}
            />
          ))}
          {saved.length > 0 && <span className="mx-1 h-4 w-px bg-border" />}
          {saved.map((color) => (
            <Swatch
              key={color}
              color={color}
              chosen={color === look.color}
              hint="Right-click or press Delete to remove"
              onClick={() => onChange({ color })}
              onRemove={() => forget(color)}
            />
          ))}
          <Button
            variant="ghost"
            className="w-7 px-0"
            aria-label="Pick a color from the screen"
            title="Pick a color from the screen"
            onClick={() => void pick()}
          >
            <Icon name="eyedropper" />
          </Button>
        </div>
      )}
      {hasSize(kind, look.method) && (
        <div role="group" aria-label="Size" className="flex items-center">
          {/* A size between two steps shows the nearest one. */}
          {SIZES.map(({ size, label, dot }) => (
            <button
              key={size}
              type="button"
              aria-label={label}
              aria-pressed={size === Math.round(look.size)}
              aria-keyshortcuts={String(size)}
              title={`${label} (${size})`}
              onClick={() => onChange({ size })}
              className={cn(
                "flex size-7 items-center justify-center rounded-full outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
                size === Math.round(look.size)
                  ? "bg-fill-strong"
                  : "text-muted-foreground hover:bg-fill",
              )}
            >
              <span
                className="rounded-full bg-current"
                style={{ width: dot, height: dot }}
              />
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

interface SwatchProps {
  color: string;
  chosen: boolean;
  hint?: string;
  onClick: () => void;
  onRemove?: () => void;
}

function Swatch({ color, chosen, hint, onClick, onRemove }: SwatchProps) {
  return (
    <button
      type="button"
      aria-label={color}
      aria-pressed={chosen}
      title={hint ? `${color}. ${hint}.` : color}
      onClick={onClick}
      onContextMenu={(event) => {
        event.preventDefault();
        onRemove?.();
      }}
      onKeyDown={(event) => {
        if (!onRemove) return;
        if (event.key !== "Delete" && event.key !== "Backspace") return;
        // The same keys delete the selected annotation.
        event.stopPropagation();
        onRemove();
      }}
      className={cn(
        "size-4.5 rounded-full shadow-[inset_0_0_0_0.5px_rgb(128_128_128/0.6)] outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
        chosen && "ring-2 ring-primary ring-offset-2 ring-offset-background",
      )}
      style={{ background: color }}
    />
  );
}
