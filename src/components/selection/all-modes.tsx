import { useEffect, useEffectEvent, useState } from "react";

import { Icon } from "@/components/icon";
import { AreaEditor } from "@/components/selection/area-editor";
import { AreaPicker } from "@/components/selection/area-picker";
import { WindowPicker } from "@/components/selection/window-picker";
import {
  centeredArea,
  moveArea,
  resizeArea,
  resizeTo,
  type Area,
  type Size,
} from "@/lib/area";
import { RATIOS as FIXED_RATIOS } from "@/lib/editor/background";
import { ARROWS } from "@/lib/keys";
import { displaySize, type OnCapture, type Session } from "@/lib/selection";
import { cn } from "@/lib/utils";

const DELAYS = [0, 3, 5, 10];
const RATIOS = { Free: null, ...FIXED_RATIOS };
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

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const { target } = event;
    // A control in the toolbar uses the same keys.
    if (
      target instanceof HTMLButtonElement ||
      target instanceof HTMLSelectElement ||
      target instanceof HTMLInputElement
    )
      return;
    if (mode !== "area" || !area) return;
    if (event.key === "Enter") onCapture({ kind: "area", area }, delay);
    const arrow = ARROWS[event.key];
    if (!arrow) return;
    const distance = (event.shiftKey ? 10 : 1) / session.scale;
    const by = { x: arrow[0] * distance, y: arrow[1] * distance };
    setArea(moveArea(area, by, displaySize()));
  });
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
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
          guides={session.guides}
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
          className={cn(
            "absolute left-1/2 flex -translate-x-1/2 items-center gap-1 rounded-full bg-neutral-800 p-1.5 text-white shadow-[inset_0_0_0_0.5px_rgb(255_255_255/0.25),0_8px_30px_rgb(0_0_0/0.4)]",
            mode === "area" && area && isBetterAtTop(area)
              ? "top-24"
              : "bottom-24",
          )}
          onPointerDown={(event) => event.stopPropagation()}
        >
          <ModeButton
            label="Area"
            pressed={mode === "area"}
            onClick={() => setMode("area")}
            icon="rectangle.dashed"
          />
          <ModeButton
            label="Window"
            pressed={mode === "window"}
            onClick={() => setMode("window")}
            icon="macwindow"
          />
          <ModeButton
            label="Fullscreen"
            onClick={() => onCapture({ kind: "fullscreen" }, delay)}
            icon="display"
          />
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
              {!area && (
                <button
                  type="button"
                  className="h-8 rounded-full px-3 hover:bg-white/10"
                  onClick={() =>
                    setArea(centeredArea(displaySize(), RATIOS[ratio]))
                  }
                >
                  Center an area
                </button>
              )}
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
                    className="ml-1 h-8 rounded-full bg-primary px-4 font-medium text-primary-foreground active:brightness-90"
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

/** Whether the toolbar covers the area at the bottom, but not at the top. */
function isBetterAtTop({ y, height }: Area): boolean {
  /** How far the toolbar is from the edge at its nearest and farthest point. */
  const [near, far] = [88, 152];
  const { height: display } = displaySize();
  const coversBottom = y < display - near && y + height > display - far;
  const coversTop = y < far && y + height > near;
  return coversBottom && !coversTop;
}

function Divider() {
  return <div className="mx-1 h-5 w-px bg-white/15" />;
}

interface ModeButtonProps {
  label: string;
  pressed?: boolean;
  icon: string;
  onClick: () => void;
}

function ModeButton({ label, pressed, icon, onClick }: ModeButtonProps) {
  return (
    <button
      type="button"
      aria-pressed={pressed}
      onClick={onClick}
      className={cn(
        "flex h-8 items-center gap-2 rounded-full px-3 hover:bg-white/10",
        pressed && "bg-white/20",
      )}
    >
      <Icon name={icon} size={14} />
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
    <span className="relative flex items-center">
      <select
        aria-label={label}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className="h-8 cursor-default appearance-none rounded-full bg-transparent pr-7 pl-3 hover:bg-white/10"
      >
        {children}
      </select>
      <Icon
        name="chevron.up.chevron.down"
        size={9}
        className="pointer-events-none absolute right-2.5 text-white/60"
      />
    </span>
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
    <div className="flex items-center gap-1 text-white/60">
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
      className="h-8 w-14 rounded-full bg-white/10 text-center text-white tabular-nums outline-none focus:ring-2 focus:ring-ring"
    />
  );
}
