import type { ReactNode } from "react";

import { Icon } from "@/components/icon";
import {
  MODES,
  type CaptureChoices,
  type Mode,
  type Ratio,
} from "@/lib/capture-choices";
import { RATIOS } from "@/lib/editor/background";
import { cn } from "@/lib/utils";

/** In seconds. */
const DELAYS = [3, 5, 10];

interface Props {
  choices: CaptureChoices;
  /** In seconds. */
  delay: number;
  atTop: boolean;
  onChoose: (change: Partial<CaptureChoices>) => void;
  onDelay: (seconds: number) => void;
  /** `null` turns the button off. */
  onCapture: (() => void) | null;
}

/** Every control stays in its place in every mode, so none moves away from the pointer. */
export function CaptureBar({
  choices: { mode, ratio },
  delay,
  atTop,
  onChoose,
  onDelay,
  onCapture,
}: Props) {
  return (
    <div
      role="toolbar"
      aria-label="Capture"
      className={cn(
        "absolute left-1/2 isolate flex -translate-x-1/2 items-center gap-1 p-1.5",
        atTop ? "top-24" : "bottom-24",
      )}
      onPointerDown={(event) => event.stopPropagation()}
    >
      {/* Its own element, because glass also grows around the names above it. */}
      <div className="glass absolute inset-0 -z-10 rounded-full" />
      {Object.entries(MODES).map(([name, { label, icon }]) => (
        <ModeButton
          key={name}
          label={label}
          icon={icon}
          pressed={mode === name}
          onClick={() => onChoose({ mode: name as Mode })}
        />
      ))}
      <Divider />
      <Choice
        label="Timer"
        shown={delay === 0 ? "Timer" : `${delay}s`}
        value={String(delay)}
        onChange={(seconds) => onDelay(Number(seconds))}
      >
        <option value="0">No timer</option>
        {DELAYS.map((seconds) => (
          <option key={seconds} value={seconds}>
            {seconds} seconds
          </option>
        ))}
      </Choice>
      <Choice
        label="Aspect ratio"
        shown={ratio ?? "Ratio"}
        value={ratio ?? ""}
        disabled={mode !== "area"}
        onChange={(name) => onChoose({ ratio: (name as Ratio) || null })}
      >
        <option value="">Any ratio</option>
        {Object.keys(RATIOS).map((name) => (
          <option key={name}>{name}</option>
        ))}
      </Choice>
      <Divider />
      <button
        type="button"
        title="Capture (↩)"
        disabled={!onCapture}
        className="h-8 rounded-full bg-primary px-4 font-medium text-primary-foreground outline-none focus-visible:ring-3 focus-visible:ring-ring/50 active:brightness-90 disabled:opacity-35"
        onClick={() => onCapture?.()}
      >
        Capture
      </button>
    </div>
  );
}

function Divider() {
  return <div className="mx-1 h-5 w-px bg-foreground/15" />;
}

interface ModeButtonProps {
  label: string;
  icon: string;
  pressed: boolean;
  onClick: () => void;
}

/** Its name shows above it. macOS has no tooltips in an app that is not active. */
function ModeButton({ label, icon, pressed, onClick }: ModeButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      aria-pressed={pressed}
      onClick={onClick}
      className={cn(
        "group relative flex h-8 w-10 items-center justify-center rounded-full outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
        pressed ? "bg-fill-strong" : "hover:bg-fill",
      )}
    >
      <Icon name={icon} size={15} />
      <span
        aria-hidden
        className="pointer-events-none absolute bottom-full mb-3 rounded-full bg-black/75 px-2.5 py-1 text-xs whitespace-nowrap text-white opacity-0 transition-opacity duration-150 group-hover:opacity-100 group-hover:delay-300 group-focus-visible:opacity-100 motion-reduce:transition-none"
      >
        {label}
      </span>
    </button>
  );
}

interface ChoiceProps {
  label: string;
  /** What the control shows while it is closed. */
  shown: string;
  value: string;
  disabled?: boolean;
  onChange: (value: string) => void;
  children: ReactNode;
}

/** The menu of macOS, below a text that can be shorter than its options. */
function Choice({
  label,
  shown,
  value,
  disabled,
  onChange,
  children,
}: ChoiceProps) {
  return (
    <span
      className={cn(
        "relative flex h-8 min-w-18 items-center justify-between gap-1.5 rounded-full px-3 tabular-nums has-focus-visible:ring-3 has-focus-visible:ring-ring/50",
        disabled ? "opacity-35" : "hover:bg-fill",
      )}
    >
      {shown}
      <Icon
        name="chevron.up.chevron.down"
        size={9}
        className="text-muted-foreground"
      />
      <select
        aria-label={label}
        value={value}
        disabled={disabled}
        onChange={(event) => {
          onChange(event.target.value);
          // The arrow keys move the area again.
          event.target.blur();
        }}
        className="absolute inset-0 cursor-default appearance-none opacity-0 outline-none"
      >
        {children}
      </select>
    </span>
  );
}
