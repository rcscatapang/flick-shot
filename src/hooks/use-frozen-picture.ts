import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

/** Loads after the selection is on screen, because it is large. */
export function useFrozenPicture() {
  const [picture, setPicture] = useState<ImageBitmap | null>(null);

  useEffect(() => {
    let closed = false;
    invoke<ArrayBuffer>("frozen_picture")
      .then((bytes) => createImageBitmap(new Blob([bytes])))
      .then((bitmap) => (closed ? bitmap.close() : setPicture(bitmap)))
      .catch((error: unknown) => console.error(error));
    return () => {
      closed = true;
    };
  }, []);
  useEffect(() => () => picture?.close(), [picture]);

  return picture;
}
