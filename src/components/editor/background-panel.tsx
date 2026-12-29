import { useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import { Button } from "@/components/button";
import { Icon } from "@/components/icon";
import { Select } from "@/components/select";
import { useSettings } from "@/hooks/use-settings";
import {
  DEFAULT_BACKGROUND,
  DESKTOP,
  frameOf,
  GRADIENTS,
  isTooLarge,
  MAX_PADDING,
  MAX_RADIUS,
  RATIOS,
  type Background,
  type Fill,
  type Preset,
} from "@/lib/editor/background";
import { visibleArea, type Document } from "@/lib/editor/document";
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
  /** Pixels per point of the capture. */
  scale: number;
  /** A slider is held, and can change the size of the frame until it is let go. */
  onHoldZoom: () => void;
  onChange: (document: Document) => void;
  /** Changes the last step instead of adding one. */
  onAmend: (document: Document) => void;
  onError: (message: string | null) => void;
}

export function BackgroundPanel({
  document,
  image,
  scale,
  onHoldZoom,
  onChange,
  onAmend,
  onError,
}: Props) {
  const { background } = document;
  const fill = background?.fill;
  const picked = useRef<string | null>(null);

  /** The system sends many colors while its panel is open. They are one step. */
  function changeColor(color: string) {
    const goesOn = fill?.kind === "color" && fill.color === picked.current;
    picked.current = color;
    if (background && goesOn) {
      const next: Fill = { kind: "color", color };
      onAmend({ ...document, background: { ...background, fill: next } });
    } else {
      change({ fill: { kind: "color", color } });
    }
  }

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
      className="w-66 shrink-0 space-y-5 overflow-y-auto border-l p-4"
    >
      <Section title="Background">
        <div className="grid grid-cols-5 gap-2">
          {GRADIENTS.map(({ name, angle, colors }) => (
            <button
              key={name}
              type="button"
              aria-label={name}
              aria-pressed={fill?.kind === "gradient" && fill.name === name}
              title={name}
              onClick={() => change({ fill: { kind: "gradient", name } })}
              className={cn(
                "h-8 rounded-lg shadow-[inset_0_0_0_0.5px_rgb(128_128_128/0.4)] outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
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
            onClick={() => (picked.current = null)}
            onChange={(event) => changeColor(event.target.value)}
            className="h-7 w-9 shrink-0 appearance-none rounded-full bg-fill p-1 [&::-webkit-color-swatch]:rounded-full [&::-webkit-color-swatch]:border-none [&::-webkit-color-swatch-wrapper]:p-0"
          />
          <Button className="px-2" onClick={() => void chooseImage()}>
            Image…
          </Button>
          <Button className="px-2" onClick={() => void changeImage(DESKTOP)}>
            Desktop
          </Button>
          <Button
            variant="ghost"
            className="px-2"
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
              onHold={onHoldZoom}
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
              <Select
                value={background.ratio ?? "free"}
                onChange={({ target }) =>
                  change({
                    ratio:
                      target.value === "free" ? null : Number(target.value),
                  })
                }
              >
                <option value="free">Like the capture</option>
                {Object.entries(RATIOS).map(([name, ratio]) => (
                  <option
                    key={name}
                    value={ratio}
                    disabled={isTooLarge(
                      frameOf(
                        visibleArea(document),
                        { ...background, ratio },
                        scale,
                      ),
                    )}
                  >
                    {name}
                  </option>
                ))}
              </Select>
            </label>
            {background.ratio && (
              <div className="flex items-center justify-between">
                Position
                <div className="grid grid-cols-3 gap-0.5 rounded-lg bg-fill p-1">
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
                            "size-4.5 rounded-sm bg-fill",
                            chosen && "bg-primary",
                          )}
                        />
                      );
                    }),
                  )}
                </div>
              </div>
            )}
            <Button
              className="w-full"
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
}: Pick<Props, "document" | "image" | "onChange" | "onError">) {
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
            className="min-w-0 flex-1 justify-start"
            title={preset.name}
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
            <Icon name="xmark" size={10} />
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
            className="h-7 min-w-0 flex-1 rounded-full bg-fill px-3 outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
          />
          <Button type="submit" className="px-2" disabled={!name.trim()}>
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
    <section className="space-y-2.5">
      <h2 className="font-semibold">{title}</h2>
      {children}
    </section>
  );
}

interface SliderProps {
  label: string;
  value: number;
  max: number;
  onHold?: () => void;
  /** The first change of a drag, which undo goes back to. */
  onStart: (value: number) => void;
  onMove: (value: number) => void;
}

function Slider({ label, value, max, onHold, onStart, onMove }: SliderProps) {
  const started = useRef(false);
  return (
    <label className="grid grid-cols-[4rem_1fr_1.75rem] items-center gap-2">
      {label}
      <input
        type="range"
        min={0}
        max={max}
        value={value}
        onPointerDown={() => {
          started.current = false;
          onHold?.();
        }}
        onKeyDown={() => (started.current = false)}
        onChange={(event) => {
          const change = started.current ? onMove : onStart;
          started.current = true;
          change(event.target.valueAsNumber);
        }}
        className="min-w-0"
      />
      <span className="text-right text-xs text-muted-foreground tabular-nums">
        {value}
      </span>
    </label>
  );
}
