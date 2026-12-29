import { useEffect, useEffectEvent } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

/** Listens for events that Rust sends to this window or to every window. */
export function useTauriEvent<T>(name: string, onEvent: (payload: T) => void) {
  const handle = useEffectEvent(onEvent);

  useEffect(() => {
    const unlisten = getCurrentWebviewWindow().listen<T>(name, (event) =>
      handle(event.payload),
    );
    return () => void unlisten.then((stop) => stop());
  }, [name]);
}
