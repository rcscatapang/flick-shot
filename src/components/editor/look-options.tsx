import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Pipette } from "lucide-react";

import { Button } from "@/components/button";
import { cn } from "@/lib/utils";
import type { Kind } from "@/lib/editor/document";
import { COLORS, saveColors, savedColors, type Look } from "@/lib/editor/tools";

/** The most colors that the list keeps. */
const MAX_SAVED = 8;

interface Props {
  /** What the options are for. */
  kind: Kind;
  look: Look;
  onChange: (changes: Partial<Look>) => void;
  onError: (message: string) => void;
}

export function LookOptions({ kind, look, onChange, onError }: Props) {
  const [saved, setSaved] = useState(savedColors);
  const hasColor =
    kind !== "spotlight" &&
    kind !== "image" &&
    (kind !== "redaction" || look.method === "solid");
  const hasSize =
    kind !== "filled" &&
    kind !== "spotlight" &&
    kind !== "image" &&
    (kind !== "redaction" || look.method !== "solid");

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
    <div className="flex items-center gap-4">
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
      {hasColor && (
        <div
          role="group"
          aria-label="Color"
          className="flex items-center gap-1"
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
              hint="Right-click to remove"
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
            <Pipette />
          </Button>
        </div>
      )}
      {hasSize && (
        <Options
          label="Size"
          value={String(look.size)}
          options={{ "1": "XS", "2": "S", "3": "M", "4": "L", "5": "XL" }}
          onChange={(size) => onChange({ size: Number(size) })}
        />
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
      className={cn(
        "size-5 rounded-full border border-black/15 outline-none focus-visible:ring-2 focus-visible:ring-ring dark:border-white/25",
        chosen && "ring-2 ring-primary ring-offset-2 ring-offset-background",
      )}
      style={{ background: color }}
    />
  );
}

interface OptionsProps<T extends string> {
  label: string;
  value: T;
  options: Record<T, string>;
  onChange: (value: T) => void;
}

export function Options<T extends string>({
  label,
  value,
  options,
  onChange,
}: OptionsProps<T>) {
  return (
    <div
      role="group"
      aria-label={label}
      className="flex rounded-md border p-0.5"
    >
      {Object.entries<string>(options).map(([name, text]) => (
        <button
          key={name}
          type="button"
          aria-pressed={name === value}
          onClick={() => onChange(name as T)}
          className={cn(
            "h-6 rounded-sm px-2 text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring",
            name === value ? "bg-accent font-medium" : "text-muted-foreground",
          )}
        >
          {text}
        </button>
      ))}
    </div>
  );
}
