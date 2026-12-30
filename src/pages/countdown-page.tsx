import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { useTauriEvent } from "@/hooks/use-tauri-event";

export default function CountdownPage() {
  const [seconds, setSeconds] = useState<number | null>(null);

  useTauriEvent<number>("countdown-tick", setSeconds);
  useEffect(() => {
    void invoke<number>("current_countdown").then((current) =>
      setSeconds((changed) => changed ?? current),
    );
  }, []);

  return (
    <button
      type="button"
      aria-label="Cancel the timer"
      onClick={() => void invoke("cancel_countdown")}
      className="flex size-full h-screen items-center justify-center rounded-full font-rounded text-5xl font-semibold tabular-nums"
    >
      {seconds}
    </button>
  );
}
