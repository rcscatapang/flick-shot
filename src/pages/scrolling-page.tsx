import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { Button } from "@/components/button";
import { useTauriEvent } from "@/hooks/use-tauri-event";

interface Progress {
  /** In pixels. */
  width: number;
  height: number;
  /** Grows with each new preview. */
  preview: number;
  /** The last picture does not continue the ones before it. */
  lost: boolean;
  automatic: boolean;
  saving: boolean;
}

export default function ScrollingPage() {
  const [progress, setProgress] = useState<Progress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const preview = useScrollingPreview(progress?.preview);

  useTauriEvent<Progress | null>("scrolling-changed", (next) => {
    setProgress(next);
    if (!next || next.automatic) setError(null);
  });
  useEffect(() => {
    void invoke<Progress | null>("current_scrolling").then((current) =>
      setProgress((changed) => changed ?? current),
    );
  }, []);

  if (!progress) return null;
  const { width, height, lost, automatic, saving } = progress;

  return (
    <div className="flex h-screen flex-col overflow-hidden rounded-xl border bg-popover text-xs text-popover-foreground select-none">
      <div className="flex min-h-0 flex-1 items-end justify-center bg-muted p-2">
        {preview && (
          <img
            src={preview}
            alt="The last part of the capture"
            className="max-h-full max-w-full object-contain"
          />
        )}
      </div>
      <div className="space-y-2 border-t p-2">
        <p className="text-muted-foreground tabular-nums">
          {width} × {height}
        </p>
        <p role="status" className={error || lost ? "text-destructive" : ""}>
          {error ?? message(progress)}
        </p>
        <Button
          className="w-full"
          disabled={saving}
          onClick={() => {
            invoke("scroll_automatically", { automatic: !automatic }).catch(
              (reason: unknown) => setError(String(reason)),
            );
          }}
        >
          {automatic ? "Stop scrolling" : "Scroll automatically"}
        </Button>
        <div className="flex gap-2">
          <Button
            className="flex-1"
            disabled={saving}
            onClick={() => void invoke("cancel_scrolling")}
          >
            Cancel
          </Button>
          <Button
            variant="primary"
            className="flex-1"
            disabled={saving}
            onClick={() => void invoke("finish_scrolling")}
          >
            Done
          </Button>
        </div>
      </div>
    </div>
  );
}

function message({ lost, automatic, saving }: Progress): string {
  if (saving) return "Saving…";
  if (lost) return "This part does not fit. Scroll back a little.";
  if (automatic) return "Scrolling to the end. Press Escape to stop.";
  return "Scroll slowly. Press Escape when you are done.";
}

function useScrollingPreview(version: number | undefined): string | null {
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    if (version === undefined) return;
    let current: string | null = null;
    let stopped = false;
    invoke<ArrayBuffer>("scrolling_preview")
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
  }, [version]);

  return url;
}
