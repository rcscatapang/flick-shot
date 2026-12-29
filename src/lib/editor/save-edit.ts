import { invoke } from "@tauri-apps/api/core";

import { frameOf } from "@/lib/editor/background";
import {
  hasRedactions,
  redactedAreas,
  visibleArea,
  type Document,
} from "@/lib/editor/document";
import { drawOverlay } from "@/lib/editor/draw";
import { drawBackdrop } from "@/lib/editor/draw-background";

/**
 * Writes the edited picture, which copy, save, drag, and pins then use. The body
 * is the length of the header in four bytes, the header, the overlay, and the
 * backdrop if there is one.
 */
export async function saveEdit(
  id: number,
  document: Document,
  image: HTMLImageElement,
  scale: number,
) {
  const visible = visibleArea(document);
  const overlay = await drawOverlay(document, image, scale);
  const frame = frameOf(visible, document.background, scale);
  const header = JSON.stringify({
    id,
    document: JSON.stringify(document),
    hasRedactions: hasRedactions(document),
    overlayLength: overlay.size,
    edit: {
      turns: document.orientation.turns,
      flipped: document.orientation.flipped,
      crop: visible,
      redacted: redactedAreas(document),
      frame: document.background && {
        x: frame.image.x,
        y: frame.image.y,
        radius: frame.radius,
      },
      outputScale: document.outputScale,
    },
  });
  const text = new TextEncoder().encode(header);
  const length = new DataView(new ArrayBuffer(4));
  length.setUint32(0, text.length, true);
  const parts: BlobPart[] = [length, text, overlay];
  if (document.background)
    parts.push(await drawBackdrop(document, image, scale));
  const body = await new Blob(parts).arrayBuffer();
  await invoke("save_edit", new Uint8Array(body));
}
