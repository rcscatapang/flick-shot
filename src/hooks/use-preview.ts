import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

/** The address of a small copy of a capture, at most `size` pixels wide and high. */
export function usePreview(id: number, size: number): string | null {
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
  }, [id, size]);

  return url;
}
