import { useEffect, useEffectEvent, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { Button } from "@/components/button";
import { Icon } from "@/components/icon";
import { Row } from "@/components/settings/fields";
import { formatKeys, keysOf } from "@/lib/keys";
import type { Tool } from "@/lib/selection";
import { cn } from "@/lib/utils";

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

  let shown = keys ? formatKeys(keys) : "None";
  if (recording) shown = "Press keys…";

  return (
    <Row label={label} error={error}>
      <Button
        aria-label={`Change the shortcut for ${label}`}
        className={cn(
          "min-w-24 tabular-nums",
          recording && "text-muted-foreground ring-3 ring-ring/50",
          !keys && "text-muted-foreground",
        )}
        onClick={() => setRecording(!recording)}
      >
        {shown}
      </Button>
      <Button
        variant="ghost"
        aria-label={`Turn off the shortcut for ${label}`}
        title="Turn off"
        className="-mr-1 w-6 px-0 text-muted-foreground"
        disabled={!keys}
        onClick={() => void change(null)}
      >
        <Icon name="xmark.circle.fill" size={13} />
      </Button>
    </Row>
  );
}
