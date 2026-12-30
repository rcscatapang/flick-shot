import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

/**
 * Loads when it is `wanted` for the first time, because it is large, and then
 * stays.
 */
export function useFrozenPicture(wanted: boolean) {
  const [started, setStarted] = useState(wanted);
  if (wanted && !started) setStarted(true);
  const [picture, setPicture] = useState<ImageBitmap | null>(null);

  useEffect(() => {
    if (!started) return;
    let closed = false;
    invoke<ArrayBuffer>("frozen_picture")
      .then((bytes) => createImageBitmap(new Blob([bytes])))
      .then((bitmap) => (closed ? bitmap.close() : setPicture(bitmap)))
      .catch((error: unknown) => console.error(error));
    return () => {
      closed = true;
    };
  }, [started]);
  useEffect(() => () => picture?.close(), [picture]);

  return picture;
}
