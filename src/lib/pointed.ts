import type { Point } from "@/lib/area";

let pointed: Element[] = [];

/**
 * Marks the card and the button at this place for the `pointed` styles. It does
 * the work of `:hover`, which WebKit has only in a window with the keys.
 */
export function point(at: Point | null) {
  const element = at && document.elementFromPoint(at.x, at.y);
  const next = ["[data-card]", "button"]
    .map((selector) => element?.closest(selector))
    .filter((found) => found != null);
  for (const before of pointed) before.removeAttribute("data-pointed");
  for (const found of next) found.setAttribute("data-pointed", "");
  pointed = next;
}

export function isPointed(): boolean {
  return pointed.length > 0;
}
