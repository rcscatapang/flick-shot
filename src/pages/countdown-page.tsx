import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { useTauriEvent } from "@/hooks/use-tauri-event";

export default function CountdownPage() {
  const [seconds, setSeconds] = useState<number | null>(null);

  useTauriEvent<number>("countdown-tick", setSeconds);

  return (
    <button
      type="button"
      aria-label="Cancel the timer"
      onClick={() => void invoke("cancel_countdown")}
      className="flex size-full h-screen items-center justify-center rounded-full border border-white/20 bg-neutral-900/90 text-5xl font-semibold text-white tabular-nums"
    >
      {seconds}
    </button>
  );
}
