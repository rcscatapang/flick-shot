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
 * is the length of the header in four bytes, the header, the overlay as PNG if
 * there are annotations, and the pixels of the backdrop if there is one.
 */
export async function saveEdit(
  id: number,
  document: Document,
  image: HTMLImageElement,
  scale: number,
) {
  const visible = visibleArea(document);
  const frame = frameOf(visible, document.background, scale);
  const backdrop =
    document.background && drawBackdrop(document, image, scale).data;
  const overlay =
    document.annotations.length > 0
      ? await drawOverlay(document, image, scale)
      : new Blob();
  const header = JSON.stringify({
    id,
    document: JSON.stringify(document),
    hasRedactions: hasRedactions(document),
    overlayLength: overlay.size,
    backdrop: backdrop && { width: frame.width, height: frame.height },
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
  const picturesAt = 4 + text.length;
  const body = new Uint8Array(
    picturesAt + overlay.size + (backdrop?.length ?? 0),
  );
  new DataView(body.buffer).setUint32(0, text.length, true);
  body.set(text, 4);
  body.set(new Uint8Array(await overlay.arrayBuffer()), picturesAt);
  if (backdrop) body.set(backdrop, picturesAt + overlay.size);
  await invoke("save_edit", body);
}
