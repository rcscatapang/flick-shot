import { invoke } from "@tauri-apps/api/core";

import { createDocument, type Document } from "@/lib/editor/document";
import { loadImage } from "@/lib/editor/images";
import { parseDocument } from "@/lib/editor/parse";
import type { CaptureRecord } from "@/lib/library";

export interface OpenCapture {
  record: CaptureRecord;
  /** The image before any edit. */
  image: HTMLImageElement;
  document: Document;
}

/** Loads a capture with its last edit, and every image that the edit uses. */
export async function openCapture(id: number): Promise<OpenCapture> {
  const [opened, png] = await Promise.all([
    invoke<{ record: CaptureRecord; document: string | null }>("load_edit", {
      id,
    }),
    invoke<ArrayBuffer>("original_picture", { id }),
  ]);
  const image = await loadImage(URL.createObjectURL(new Blob([png])));
  const size = { width: image.naturalWidth, height: image.naturalHeight };
  const document = opened.document
    ? parseDocument(opened.document, size)
    : createDocument(size);
  await Promise.all(imagesOf(document).map(loadImage));
  return { record: opened.record, image, document };
}

function imagesOf({ annotations, background }: Document): string[] {
  const images = annotations.flatMap((annotation) =>
    annotation.kind === "image" ? [annotation.source] : [],
  );
  if (background?.fill.kind === "image") images.push(background.fill.source);
  return images;
}
