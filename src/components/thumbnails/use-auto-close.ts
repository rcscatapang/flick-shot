import { useEffect, useEffectEvent } from "react";
import { invoke } from "@tauri-apps/api/core";

/** How long to wait before looking again, while the pointer is on the cards. */
const RETRY = 1000;

/** Closes a card after `seconds`, but never while someone uses it. */
export function useAutoClose(
  seconds: number | null,
  busy: boolean,
  onClose: () => void,
) {
  const closeIfUnused = useEffectEvent(async () => {
    if (busy || (await invoke<boolean>("pointer_on_thumbnails"))) return false;
    onClose();
    return true;
  });

  useEffect(() => {
    if (seconds === null) return;
    let timer = setTimeout(check, seconds * 1000);
    let stopped = false;
    async function check() {
      const closed = await closeIfUnused();
      if (!closed && !stopped) timer = setTimeout(check, RETRY);
    }
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [seconds]);
}
