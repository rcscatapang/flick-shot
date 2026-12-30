import { useEffect, useEffectEvent, useState } from "react";

import { AreaEditor } from "@/components/selection/area-editor";
import { AreaPicker } from "@/components/selection/area-picker";
import { CaptureBar } from "@/components/selection/capture-bar";
import { WindowPicker } from "@/components/selection/window-picker";
import { centeredArea, moveArea, resizeTo, type Area } from "@/lib/area";
import {
  saveCaptureChoices,
  savedCaptureChoices,
  type CaptureChoices,
} from "@/lib/capture-choices";
import { RATIOS } from "@/lib/editor/background";
import { ARROWS } from "@/lib/keys";
import {
  displaySize,
  type OnCapture,
  type Session,
  type Target,
} from "@/lib/selection";

/** The room for the size below an area, in points. */
const LABEL_ROOM = 40;
/** How far the bar is from the edge at its nearest and farthest point. */
const BAR = { near: 88, far: 152 };

interface Props {
  session: Session;
  onCapture: OnCapture;
}

/** Every way to capture, with a timer and an area that can be changed first. */
export function AllModes({ session, onCapture }: Props) {
  const [choices, setChoices] = useState(savedCaptureChoices);
  const { mode } = choices;
  const ratio = choices.ratio && RATIOS[choices.ratio];
  const [area, setArea] = useState(() => firstArea(session, ratio));
  const [delay, setDelay] = useState(0);
  const [active, setActive] = useState(session.pointer !== null);

  function choose(change: Partial<CaptureChoices>) {
    const next = { ...choices, ...change };
    setChoices(next);
    saveCaptureChoices(next);
    if (area && next.ratio) setArea(withRatio(area, RATIOS[next.ratio]));
  }

  /** `null` while there is nothing that the button could capture. */
  let target: Target | null = null;
  if (mode === "area" && area) target = { kind: "area", area };
  else if (mode === "fullscreen") target = { kind: "fullscreen" };

  function capture() {
    if (target) onCapture(target, delay);
  }

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const focused = event.target;
    // These use the same keys.
    if (
      focused instanceof HTMLButtonElement ||
      focused instanceof HTMLInputElement
    )
      return;
    if (event.key === "Enter") {
      event.preventDefault();
      capture();
      return;
    }
    const arrow = ARROWS[event.key];
    const opensMenu = focused instanceof HTMLSelectElement;
    if (!arrow || opensMenu || mode !== "area" || !area) return;
    const distance = (event.shiftKey ? 10 : 1) / session.scale;
    const by = { x: arrow[0] * distance, y: arrow[1] * distance };
    setArea(moveArea(area, by, displaySize()));
  });
  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const shownArea = mode === "area" ? area : null;
  const atTop = shownArea !== null && isBetterAtTop(shownArea);

  return (
    <div
      className="absolute inset-0"
      onPointerEnter={() => {
        setActive(true);
        // The person may have changed them on another display.
        setChoices(savedCaptureChoices());
      }}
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
      {mode === "fullscreen" && (
        <div
          className={
            active
              ? "absolute inset-0 cursor-camera bg-primary/25"
              : "absolute inset-0 bg-black/20"
          }
          onPointerUp={(event) => event.button === 0 && capture()}
        />
      )}
      {mode === "area" && !area && (
        <AreaPicker
          scale={session.scale}
          pointer={session.pointer}
          ratio={ratio}
          guides={session.guides}
          onPick={setArea}
        />
      )}
      {shownArea && (
        // A click outside the area starts a new one.
        <div className="absolute inset-0" onPointerDown={() => setArea(null)}>
          <AreaEditor
            area={shownArea}
            scale={session.scale}
            ratio={ratio}
            labelAtTop={!atTop && coversLabel(shownArea)}
            onChange={setArea}
          />
        </div>
      )}
      {(active || shownArea) && (
        <CaptureBar
          choices={choices}
          delay={delay}
          atTop={atTop}
          onChoose={choose}
          onDelay={setDelay}
          onCapture={target && capture}
        />
      )}
    </div>
  );
}

/** Only the display with the pointer starts with an area. */
function firstArea(session: Session, ratio: number | null): Area | null {
  if (!session.pointer) return null;
  const { lastArea } = session;
  if (!lastArea) return centeredArea(displaySize(), ratio);
  return ratio ? withRatio(lastArea, ratio) : lastArea;
}

function withRatio(area: Area, ratio: number): Area {
  const { width } = area;
  return resizeTo(area, { width, height: width / ratio }, displaySize(), true);
}

/** Whether the bar covers the area at the bottom, but not at the top. */
function isBetterAtTop({ y, height }: Area): boolean {
  const { height: display } = displaySize();
  const coversBottom =
    y < display - BAR.near && y + height + LABEL_ROOM > display - BAR.far;
  const coversTop = y < BAR.far && y + height > BAR.near;
  return coversBottom && !coversTop;
}

/** Whether the bar at the bottom covers the size below the area. */
function coversLabel({ y, height }: Area): boolean {
  const { height: display } = displaySize();
  const bottom = y + height;
  return bottom < display - BAR.near && bottom + LABEL_ROOM > display - BAR.far;
}
