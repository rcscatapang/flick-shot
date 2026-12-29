import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { useTauriEvent } from "@/hooks/use-tauri-event";
import type { Settings } from "@/lib/settings";

/** The current settings, also after another window changes them. */
export function useSettings(): Settings | null {
  const [settings, setSettings] = useState<Settings | null>(null);

  useTauriEvent<Settings>("settings-changed", setSettings);
  useEffect(() => {
    void invoke<Settings>("get_settings").then(setSettings);
  }, []);

  return settings;
}
