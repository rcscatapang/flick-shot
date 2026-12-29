import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import type { CaptureRecord } from "@/lib/library";

/**
 * The address of a small copy of a capture. It loads after `delay` milliseconds,
 * so that a row that is only scrolled past loads nothing.
 */
export function usePreview(
  { id, version }: Pick<CaptureRecord, "id" | "version">,
  delay: number,
): string | null {
  return usePng("capture_preview", id, version, delay);
}

/** The address of the end of a scrolling capture, once there is a `version`. */
export function useScrollingPreview(
  version: number | undefined,
): string | null {
  return usePng("scrolling_preview", undefined, version, 0);
}

/** Loads a PNG from Rust, and again for each new `version`. */
function usePng(
  command: string,
  id: number | undefined,
  version: number | undefined,
  delay: number,
): string | null {
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    if (version === undefined) return;
    let current: string | null = null;
    let stopped = false;
    const timer = setTimeout(load, delay);
    function load() {
      invoke<ArrayBuffer>(command, { id })
        .then((png) => {
          if (stopped) return;
          current = URL.createObjectURL(new Blob([png], { type: "image/png" }));
          setUrl(current);
        })
        .catch((error: unknown) => console.error(error));
    }
    return () => {
      stopped = true;
      clearTimeout(timer);
      if (current) URL.revokeObjectURL(current);
    };
  }, [command, id, version, delay]);

  return url;
}
