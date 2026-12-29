import { useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { X } from "lucide-react";

import { Button } from "@/components/button";
import { useSettings } from "@/hooks/use-settings";
import {
  DEFAULT_BACKGROUND,
  DESKTOP,
  GRADIENTS,
  MAX_PADDING,
  MAX_RADIUS,
  RATIOS,
  type Background,
  type Fill,
  type Preset,
} from "@/lib/editor/background";
import type { Document } from "@/lib/editor/document";
import {
  applyPreset,
  balancedCrop,
  loadFill,
  presetOf,
} from "@/lib/editor/draw-background";
import { cn } from "@/lib/utils";

const PLACES = [0, 0.5, 1];
const PLACE_NAMES = {
  x: { 0: "left", 0.5: "center", 1: "right" } as Record<number, string>,
  y: { 0: "Top", 0.5: "Middle", 1: "Bottom" } as Record<number, string>,
};

interface Props {
  document: Document;
  image: HTMLImageElement;
  onChange: (document: Document) => void;
  /** Changes the last step instead of adding one. */
  onAmend: (document: Document) => void;
  onError: (message: string | null) => void;
}

export function BackgroundPanel({
  document,
  image,
  onChange,
  onAmend,
  onError,
}: Props) {
  const { background } = document;
  const fill = background?.fill;

  function change(changes: Partial<Background>) {
    onChange({
      ...document,
      background: { ...(background ?? DEFAULT_BACKGROUND), ...changes },
    });
  }

  async function changeImage(from: string) {
    try {
      const loaded: Fill = await loadFill(from);
      change({ fill: loaded });
      onError(null);
    } catch (reason) {
      onError(String(reason));
    }
  }

  async function chooseImage() {
    const extensions = ["png", "jpg", "jpeg", "heic", "webp", "tiff"];
    const path = await open({ filters: [{ name: "Images", extensions }] });
    if (path) await changeImage(path);
  }

  return (
    <aside
      aria-label="Background"
      className="w-60 shrink-0 space-y-4 overflow-y-auto border-l p-3 text-xs"
    >
      <Section title="Background">
        <div className="grid grid-cols-5 gap-1.5">
          {GRADIENTS.map(({ name, angle, colors }) => (
            <button
              key={name}
              type="button"
              aria-label={name}
              aria-pressed={fill?.kind === "gradient" && fill.name === name}
              title={name}
              onClick={() => change({ fill: { kind: "gradient", name } })}
              className={cn(
                "h-7 rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring",
                fill?.kind === "gradient" &&
                  fill.name === name &&
                  "ring-2 ring-primary ring-offset-2 ring-offset-background",
              )}
              style={{
                background: `linear-gradient(${angle}deg, ${colors.join(",")})`,
              }}
            />
          ))}
        </div>
        <div className="flex gap-1.5">
          <input
            type="color"
            aria-label="Plain color"
            title="Plain color"
            value={fill?.kind === "color" ? fill.color : "#ffffff"}
            onChange={(event) =>
              change({ fill: { kind: "color", color: event.target.value } })
            }
            className="h-7 w-9 rounded-md border border-input bg-background p-0.5"
          />
          <Button className="px-2 text-xs" onClick={() => void chooseImage()}>
            Image…
          </Button>
          <Button
            className="px-2 text-xs"
            onClick={() => void changeImage(DESKTOP)}
          >
            Desktop
          </Button>
          <Button
            variant="ghost"
            className="px-2 text-xs"
            disabled={!background}
            onClick={() => onChange({ ...document, background: null })}
          >
            None
          </Button>
        </div>
      </Section>
      {background && (
        <>
          <Section title="Layout">
            <Slider
              label="Padding"
              value={background.padding}
              max={MAX_PADDING}
              onStart={(padding) => change({ padding })}
              onMove={(padding) =>
                onAmend({ ...document, background: { ...background, padding } })
              }
            />
            <Slider
              label="Corners"
              value={background.radius}
              max={MAX_RADIUS}
              onStart={(radius) => change({ radius })}
              onMove={(radius) =>
                onAmend({ ...document, background: { ...background, radius } })
              }
            />
            <Slider
              label="Shadow"
              value={background.shadow}
              max={100}
              onStart={(shadow) => change({ shadow })}
              onMove={(shadow) =>
                onAmend({ ...document, background: { ...background, shadow } })
              }
            />
            <label className="flex items-center justify-between">
              Ratio
              <select
                value={background.ratio ?? "free"}
                onChange={({ target }) =>
                  change({
                    ratio:
                      target.value === "free" ? null : Number(target.value),
                  })
                }
                className="h-7 rounded-md border border-input bg-background px-2"
              >
                <option value="free">Like the capture</option>
                {Object.entries(RATIOS).map(([name, ratio]) => (
                  <option key={name} value={ratio}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
            {background.ratio && (
              <div className="flex items-center justify-between">
                Position
                <div className="grid grid-cols-3 gap-0.5 rounded-md border p-1">
                  {PLACES.flatMap((y) =>
                    PLACES.map((x) => {
                      const chosen =
                        background.align.x === x && background.align.y === y;
                      return (
                        <button
                          key={`${x} ${y}`}
                          type="button"
                          aria-label={`${PLACE_NAMES.y[y]} ${PLACE_NAMES.x[x]}`}
                          aria-pressed={chosen}
                          onClick={() => change({ align: { x, y } })}
                          className={cn(
                            "size-4 rounded-sm hover:bg-accent",
                            chosen && "bg-primary hover:bg-primary",
                          )}
                        />
                      );
                    }),
                  )}
                </div>
              </div>
            )}
            <Button
              className="w-full text-xs"
              title="Evens out the space around the content"
              onClick={() =>
                onChange({
                  ...document,
                  crop: balancedCrop(document, image),
                  background: { ...background, balance: true },
                })
              }
            >
              Balance the space
            </Button>
          </Section>
        </>
      )}
      <Presets
        document={document}
        image={image}
        onChange={onChange}
        onError={onError}
      />
    </aside>
  );
}

function Presets({
  document,
  image,
  onChange,
  onError,
}: Omit<Props, "onAmend">) {
  const settings = useSettings();
  const [name, setName] = useState("");
  const { background } = document;

  if (!settings) return null;
  const { presets } = settings;

  function save(next: Preset[]) {
    invoke("update_settings", {
      settings: { ...settings, presets: next },
    }).catch((reason: unknown) => onError(String(reason)));
  }

  async function use(preset: Preset) {
    const applied = await applyPreset(document, preset, image);
    onChange(applied.document);
    onError(applied.problem);
  }

  /** A preset with the same name is replaced. */
  function add() {
    if (!background || !name.trim()) return;
    const others = presets.filter((preset) => preset.name !== name.trim());
    save([...others, presetOf(name.trim(), background)]);
    setName("");
  }

  return (
    <Section title="Presets">
      {presets.map((preset) => (
        <div key={preset.name} className="flex items-center gap-1">
          <Button
            className="min-w-0 flex-1 justify-start text-xs"
            onClick={() => void use(preset)}
          >
            <span className="truncate">{preset.name}</span>
          </Button>
          <Button
            variant="ghost"
            className="w-7 px-0"
            aria-label={`Delete the preset ${preset.name}`}
            onClick={() => save(presets.filter((other) => other !== preset))}
          >
            <X />
          </Button>
        </div>
      ))}
      {background ? (
        <form
          className="flex gap-1"
          onSubmit={(event) => {
            event.preventDefault();
            add();
          }}
        >
          <input
            aria-label="Name of the new preset"
            placeholder="Name"
            maxLength={40}
            value={name}
            onChange={(event) => setName(event.target.value)}
            className="h-7 min-w-0 flex-1 rounded-md border border-input bg-background px-2 outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
          <Button
            type="submit"
            className="px-2 text-xs"
            disabled={!name.trim()}
          >
            Save
          </Button>
        </form>
      ) : (
        presets.length === 0 && (
          <p className="text-muted-foreground">
            Choose a background to save one.
          </p>
        )
      )}
    </Section>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="space-y-2">
      <h2 className="font-semibold">{title}</h2>
      {children}
    </section>
  );
}

interface SliderProps {
  label: string;
  value: number;
  max: number;
  /** The first change of a drag, which undo goes back to. */
  onStart: (value: number) => void;
  onMove: (value: number) => void;
}

function Slider({ label, value, max, onStart, onMove }: SliderProps) {
  const started = useRef(false);
  return (
    <label className="grid grid-cols-[4rem_1fr_2rem] items-center gap-2">
      {label}
      <input
        type="range"
        min={0}
        max={max}
        value={value}
        onPointerDown={() => (started.current = false)}
        onKeyDown={() => (started.current = false)}
        onChange={(event) => {
          const change = started.current ? onMove : onStart;
          started.current = true;
          change(event.target.valueAsNumber);
        }}
        className="min-w-0 accent-primary"
      />
      <span className="text-right text-muted-foreground tabular-nums">
        {value}
      </span>
    </label>
  );
}
