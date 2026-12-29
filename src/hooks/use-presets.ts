import { invoke } from "@tauri-apps/api/core";

import { useTauriEvent } from "@/hooks/use-tauri-event";
import type { Preset } from "@/lib/editor/background";
import { applyPreset } from "@/lib/editor/draw-background";
import { openCapture } from "@/lib/editor/open";
import { saveEdit } from "@/lib/editor/save-edit";

async function apply(id: number, preset: Preset): Promise<string | null> {
  try {
    const { record, image, document } = await openCapture(id);
    const applied = await applyPreset(document, preset, image);
    await saveEdit(id, applied.document, image, record.scale);
    return applied.problem;
  } catch (reason) {
    return String(reason);
  }
}

/** Puts new captures on a background when Rust asks for it. */
export function usePresets() {
  useTauriEvent<{ id: number; preset: Preset }>(
    "apply-preset",
    ({ id, preset }) => {
      void apply(id, preset).then((problem) =>
        invoke("preset_applied", { id, problem }),
      );
    },
  );
}
