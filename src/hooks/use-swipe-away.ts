import { useRef, type WheelEvent } from "react";

import { START, swipeBy, type Swipe } from "@/lib/swipe";

/** Without an event for this long, the fingers rest. In milliseconds. */
const REST = 120;
/** How long a card takes to leave, in milliseconds. */
const LEAVE_TIME = 180;

/**
 * Two fingers push a card off the side of the screen that it is on. A card has
 * the attribute `data-swipe` with its key. A drag with the button down is taken,
 * because it carries the file into another app.
 */
export function useSwipeAway(outwards: 1 | -1, onAway: (key: number) => void) {
  const swipe = useRef<Swipe>(START);
  const card = useRef<HTMLElement | null>(null);
  const resting = useRef<ReturnType<typeof setTimeout>>(undefined);

  function rest() {
    // Without its own styles, the card goes back with the transition it has.
    if (swipe.current.kind === "follow") card.current?.removeAttribute("style");
    swipe.current = START;
    card.current = null;
  }

  return function onWheel(event: WheelEvent) {
    clearTimeout(resting.current);
    resting.current = setTimeout(rest, REST);
    if (swipe.current === START && event.target instanceof Element) {
      card.current = event.target.closest<HTMLElement>("[data-swipe]");
    }
    const element = card.current;
    if (!element) return;
    const sign = followsFingers(event.nativeEvent) ? -1 : 1;
    const by = { x: event.deltaX * sign, y: event.deltaY * sign };
    const width = element.offsetWidth;
    const next = swipeBy(swipe.current, by, outwards, width);
    swipe.current = next;
    if (next.kind === "follow") {
      element.style.transition = "none";
      element.style.translate = `${next.offset * outwards}px 0`;
      element.style.opacity = String(1 - next.offset / width);
    } else if (next.kind === "gone") {
      element.style.transition = "";
      element.style.translate = `${outwards * 100}% 0`;
      element.style.opacity = "0";
      setTimeout(() => onAway(Number(element.dataset.swipe)), LEAVE_TIME);
    }
  };
}

/** Whether "Natural scrolling" is on. Only WebKit says so. */
function followsFingers(event: object): boolean {
  return (
    !("webkitDirectionInvertedFromDevice" in event) ||
    event.webkitDirectionInvertedFromDevice === true
  );
}
