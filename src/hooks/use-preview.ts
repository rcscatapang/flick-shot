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
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    let current: string | null = null;
    let stopped = false;
    const timer = setTimeout(load, delay);
    function load() {
      invoke<ArrayBuffer>("capture_preview", { id })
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
  }, [id, version, delay]);

  return url;
}
