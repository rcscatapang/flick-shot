import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import type { CaptureRecord } from "@/lib/library";

/** The address of a small copy of a capture, at most `size` pixels wide and high. */
export function usePreview(
  { id, version }: Pick<CaptureRecord, "id" | "version">,
  size: number,
): string | null {
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    let current: string | null = null;
    let stopped = false;
    invoke<ArrayBuffer>("capture_preview", { id, size })
      .then((png) => {
        if (stopped) return;
        current = URL.createObjectURL(new Blob([png], { type: "image/png" }));
        setUrl(current);
      })
      .catch((error: unknown) => console.error(error));
    return () => {
      stopped = true;
      if (current) URL.revokeObjectURL(current);
    };
  }, [id, version, size]);

  return url;
}
