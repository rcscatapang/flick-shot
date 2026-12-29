import { useEffect, useEffectEvent, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { X } from "lucide-react";

import { Button } from "@/components/button";
import { Row } from "@/components/settings/fields";
import { formatKeys, keysOf } from "@/lib/keys";
import type { Tool } from "@/lib/selection";

interface Props {
  tool: Tool;
  label: string;
  keys: string | null;
}

export function ShortcutRow({ tool, label, keys }: Props) {
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function change(next: string | null) {
    setRecording(false);
    try {
      await invoke("set_shortcut", { tool, keys: next });
      setError(null);
    } catch (reason) {
      setError(String(reason));
    }
  }

  const record = useEffectEvent((event: KeyboardEvent) => {
    event.preventDefault();
    if (event.code === "Escape") return setRecording(false);
    const pressed = keysOf(event);
    if (pressed) void change(pressed);
  });
  const stop = useEffectEvent(() => setRecording(false));
  useEffect(() => {
    if (!recording) return;
    void invoke("pause_shortcuts", { paused: true });
    window.addEventListener("keydown", record);
    window.addEventListener("blur", stop);
    return () => {
      window.removeEventListener("keydown", record);
      window.removeEventListener("blur", stop);
      void invoke("pause_shortcuts", { paused: false });
    };
  }, [recording]);

  return (
    <Row label={label} error={error}>
      <Button
        aria-label={`Change the shortcut for ${label}`}
        className="min-w-24"
        onClick={() => setRecording(!recording)}
      >
        {recording ? "Press keys…" : keys ? formatKeys(keys) : "None"}
      </Button>
      <Button
        variant="ghost"
        aria-label={`Turn off the shortcut for ${label}`}
        className="w-7 px-0"
        disabled={!keys}
        onClick={() => void change(null)}
      >
        <X />
      </Button>
    </Row>
  );
}
