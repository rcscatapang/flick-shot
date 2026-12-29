import { useEffect, useEffectEvent, useState } from "react";
import { AppWindow, Monitor, Scan } from "lucide-react";

import { AreaEditor } from "@/components/selection/area-editor";
import { AreaPicker } from "@/components/selection/area-picker";
import { WindowPicker } from "@/components/selection/window-picker";
import { resizeArea, resizeTo, type Area } from "@/lib/area";
import { displaySize, type OnCapture, type Session } from "@/lib/selection";
import { cn } from "@/lib/utils";

const DELAYS = [0, 3, 5, 10];
const RATIOS = {
  Free: null,
  "1:1": 1,
  "4:3": 4 / 3,
  "3:2": 3 / 2,
  "16:9": 16 / 9,
  "9:16": 9 / 16,
};
type Ratio = keyof typeof RATIOS;

interface Props {
  session: Session;
  onCapture: OnCapture;
}

/** Every way to capture, with a timer and an area that can be changed first. */
export function AllModes({ session, onCapture }: Props) {
  const [mode, setMode] = useState<"area" | "window">("area");
  const [area, setArea] = useState(session.lastArea);
  const [delay, setDelay] = useState(0);
  const [ratio, setRatio] = useState<Ratio>("Free");
  const [active, setActive] = useState(session.pointer !== null);

  const captureOnEnter = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== "Enter") return;
    if (mode === "area" && area) onCapture({ kind: "area", area }, delay);
  });
  useEffect(() => {
    window.addEventListener("keydown", captureOnEnter);
    return () => window.removeEventListener("keydown", captureOnEnter);
  }, []);

  function lockRatio(next: Ratio) {
    setRatio(next);
    const value = RATIOS[next];
    if (!area || !value) return;
    const right = { x: area.x + area.width, y: area.y };
    setArea(resizeArea(area, "e", right, displaySize(), value));
  }

  return (
    <div
      className="absolute inset-0"
      onPointerEnter={() => setActive(true)}
      onPointerLeave={() => setActive(false)}
    >
      {mode === "window" && (
        <WindowPicker
          windows={session.windows}
          pointer={session.pointer}
          shadow={session.windowShadow}
          onPick={(id, shadow) =>
            onCapture({ kind: "window", id, shadow }, delay)
          }
        />
      )}
      {mode === "area" && !area && (
        <AreaPicker
          scale={session.scale}
          pointer={session.pointer}
          ratio={RATIOS[ratio]}
          onPick={setArea}
        />
      )}
      {mode === "area" && area && (
        // A click outside the area starts a new one.
        <div className="absolute inset-0" onPointerDown={() => setArea(null)}>
          <AreaEditor
            area={area}
            scale={session.scale}
            ratio={RATIOS[ratio]}
            onChange={setArea}
          />
        </div>
      )}
      {(active || area) && (
        <div
          role="toolbar"
          aria-label="Capture"
          className="absolute bottom-24 left-1/2 flex -translate-x-1/2 items-center gap-1 rounded-xl border border-white/15 bg-neutral-900/95 p-1.5 text-sm text-white shadow-2xl"
          onPointerDown={(event) => event.stopPropagation()}
        >
          <ModeButton
            label="Area"
            pressed={mode === "area"}
            onClick={() => setMode("area")}
          >
            <Scan />
          </ModeButton>
          <ModeButton
            label="Window"
            pressed={mode === "window"}
            onClick={() => setMode("window")}
          >
            <AppWindow />
          </ModeButton>
          <ModeButton
            label="Fullscreen"
            onClick={() => onCapture({ kind: "fullscreen" }, delay)}
          >
            <Monitor />
          </ModeButton>
          <Divider />
          <Choice
            label="Timer"
            value={String(delay)}
            onChange={(v) => setDelay(Number(v))}
          >
            {DELAYS.map((seconds) => (
              <option key={seconds} value={seconds}>
                {seconds === 0 ? "No timer" : `${seconds} seconds`}
              </option>
            ))}
          </Choice>
          {mode === "area" && (
            <>
              <Choice
                label="Aspect ratio"
                value={ratio}
                onChange={(value) => lockRatio(value as Ratio)}
              >
                {Object.keys(RATIOS).map((name) => (
                  <option key={name}>{name}</option>
                ))}
              </Choice>
              {area && (
                <>
                  <SizeFields
                    area={area}
                    scale={session.scale}
                    ratio={RATIOS[ratio]}
                    onChange={setArea}
                  />
                  <button
                    type="button"
                    className="ml-1 h-8 rounded-lg bg-primary px-3 font-medium text-primary-foreground hover:bg-primary/90"
                    onClick={() => onCapture({ kind: "area", area }, delay)}
                  >
                    Capture
                  </button>
                </>
              )}
            </>
          )}
        </div>
      )}
    </div>
  );
}

function Divider() {
  return <div className="mx-1 h-5 w-px bg-white/15" />;
}

interface ModeButtonProps {
  label: string;
  pressed?: boolean;
  onClick: () => void;
  children: React.ReactNode;
}

function ModeButton({ label, pressed, onClick, children }: ModeButtonProps) {
  return (
    <button
      type="button"
      aria-pressed={pressed}
      onClick={onClick}
      className={cn(
        "flex h-8 items-center gap-1.5 rounded-lg px-2.5 hover:bg-white/10 [&_svg]:size-4",
        pressed && "bg-white/20",
      )}
    >
      {children}
      {label}
    </button>
  );
}

interface ChoiceProps {
  label: string;
  value: string;
  onChange: (value: string) => void;
  children: React.ReactNode;
}

function Choice({ label, value, onChange, children }: ChoiceProps) {
  return (
    <select
      aria-label={label}
      value={value}
      onChange={(event) => onChange(event.target.value)}
      className="h-8 appearance-none rounded-lg bg-transparent px-2.5 hover:bg-white/10"
    >
      {children}
    </select>
  );
}

interface SizeFieldsProps {
  area: Area;
  scale: number;
  ratio: number | null;
  onChange: (area: Area) => void;
}

/** In pixels, because that is the size of the picture. */
function SizeFields({ area, scale, ratio, onChange }: SizeFieldsProps) {
  function change(size: { width?: number; height?: number }) {
    const width = size.width ?? (ratio ? size.height! * ratio : area.width);
    const height = size.height ?? (ratio ? size.width! / ratio : area.height);
    onChange(resizeTo(area, { width, height }, displaySize()));
  }

  return (
    <div className="flex items-center gap-1 text-white/60">
      <PixelField
        label="Width"
        value={Math.round(area.width * scale)}
        onChange={(pixels) => change({ width: pixels / scale })}
      />
      ×
      <PixelField
        label="Height"
        value={Math.round(area.height * scale)}
        onChange={(pixels) => change({ height: pixels / scale })}
      />
    </div>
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

  function apply() {
    const pixels = Number(text);
    if (text !== null && pixels >= 1) onChange(pixels);
    setText(null);
  }

  return (
    <input
      aria-label={label}
      inputMode="numeric"
      value={text ?? value}
      onChange={(event) => setText(event.target.value.replace(/\D/g, ""))}
      onBlur={apply}
      onKeyDown={(event) => {
        if (event.key !== "Enter") return;
        event.stopPropagation();
        apply();
      }}
      className="h-8 w-14 rounded-lg bg-white/10 text-center text-white tabular-nums outline-none focus:ring-2 focus:ring-ring"
    />
  );
}
