import { useEffect, useEffectEvent, useState } from "react";
import { flushSync } from "react-dom";
import { invoke } from "@tauri-apps/api/core";

import { AllModes } from "@/components/selection/all-modes";
import { AreaPicker } from "@/components/selection/area-picker";
import { WindowPicker } from "@/components/selection/window-picker";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { nextPaint } from "@/lib/next-paint";
import type { OnCapture, Session } from "@/lib/selection";

export default function SelectionPage() {
  const [session, setSession] = useState<Session | null>(null);

  useTauriEvent<Session>("selection-started", setSession);
  useTauriEvent("selection-closed", () => setSession(null));
  useEffect(() => {
    void invoke<Session | null>("current_selection").then((current) =>
      setSession((started) => started ?? current),
    );
  }, []);

  /** The panel keeps its last frame, so it must be blank before it hides. */
  async function finish(command: string, args?: Record<string, unknown>) {
    flushSync(() => setSession(null));
    await nextPaint();
    await invoke(command, args);
  }

  const cancelOnEscape = useEffectEvent((event: KeyboardEvent) => {
    if (event.key === "Escape" && session) void finish("cancel_selection");
  });
  useEffect(() => {
    window.addEventListener("keydown", cancelOnEscape);
    return () => window.removeEventListener("keydown", cancelOnEscape);
  }, []);

  if (!session) return null;
  return (
    <div
      className="fixed inset-0 overflow-hidden select-none"
      onContextMenu={(event) => {
        event.preventDefault();
        void finish("cancel_selection");
      }}
    >
      <Picker
        session={session}
        onCapture={(target, delay = 0) =>
          void finish("finish_selection", { target, delay })
        }
      />
    </div>
  );
}

interface PickerProps {
  session: Session;
  onCapture: OnCapture;
}

function Picker({ session, onCapture }: PickerProps) {
  if (session.tool === "all") {
    return <AllModes session={session} onCapture={onCapture} />;
  }
  if (session.tool === "window") {
    return (
      <WindowPicker
        windows={session.windows}
        pointer={session.pointer}
        shadow={session.windowShadow}
        onPick={(id, shadow) => onCapture({ kind: "window", id, shadow })}
      />
    );
  }
  return (
    <AreaPicker
      scale={session.scale}
      pointer={session.pointer}
      guides={session.guides}
      onPick={(area) => onCapture({ kind: "area", area })}
    />
  );
}
