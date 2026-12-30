import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { CaptureCard } from "@/components/thumbnails/capture-card";
import { NoticeCard } from "@/components/thumbnails/notice-card";
import { usePresets } from "@/hooks/use-presets";
import { useSwipeAway } from "@/hooks/use-swipe-away";
import { TextCard } from "@/components/thumbnails/text-card";
import { useSettings } from "@/hooks/use-settings";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import type { Point } from "@/lib/area";
import type { Card } from "@/lib/library";
import { nextPaint } from "@/lib/next-paint";
import { point } from "@/lib/pointed";
import { cn } from "@/lib/utils";

/** In points. */
const WIDTHS = { small: 170, medium: 210, large: 290 };
/** The space around the cards, which holds their shadows. */
const MARGIN = 16;

export default function ThumbnailsPage() {
  const [cards, setCards] = useState<Card[]>([]);
  const settings = useSettings();
  const page = useRef<HTMLElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [scrolls, setScrolls] = useState(false);
  const isReady = settings !== null;
  usePresets();
  const newest = cards.at(-1)?.key;
  const onWheel = useSwipeAway(
    settings?.thumbnailCorner.endsWith("Left") ? -1 : 1,
    close,
  );

  useTauriEvent<Card[]>("thumbnails-changed", setCards);
  useTauriEvent<Point | null>("thumbnails-pointer", point);
  useEffect(() => {
    void invoke<Card[]>("thumbnails").then(setCards);
  }, []);

  // The panel hides only after the last card is gone from the page, so it does
  // not flash when the panel shows again.
  useEffect(() => {
    let stopped = false;
    void nextPaint().then(() => {
      const size = list.current?.getBoundingClientRect();
      if (stopped || !size) return;
      return invoke("fit_thumbnails", {
        width: size.width,
        height: size.height,
      });
    });
    return () => {
      stopped = true;
    };
  }, [cards, settings]);

  // A card can also grow later, such as when it shows an error. A hidden page
  // has no cards, and the effect above hides it.
  useEffect(() => {
    if (!isReady || !page.current || !list.current) return;
    const [outer, inner] = [page.current, list.current];
    const observer = new ResizeObserver(() => {
      const { width, height } = inner.getBoundingClientRect();
      setScrolls(height > outer.clientHeight + 1);
      if (height > 0) void invoke("fit_thumbnails", { width, height });
    });
    observer.observe(outer);
    observer.observe(inner);
    return () => observer.disconnect();
  }, [isReady]);

  useEffect(() => {
    if (newest === undefined) return;
    document.getElementById(`card-${newest}`)?.scrollIntoView();
  }, [newest]);

  if (!settings) return null;

  const width = WIDTHS[settings.thumbnailSize];
  // The newest card is the one in the corner.
  const fromTop = settings.thumbnailCorner.startsWith("top");
  const ordered = fromTop ? [...cards].reverse() : cards;

  return (
    <main
      ref={page}
      onWheel={onWheel}
      className={cn(
        "h-screen overflow-y-auto [scrollbar-width:none]",
        // Shows that there are more cards on the side of the old ones.
        scrolls && (fromTop ? "mask-b-from-90%" : "mask-t-from-90%"),
      )}
    >
      <div
        ref={list}
        className={cn("flex flex-col gap-3", cards.length === 0 && "hidden")}
        style={{ width: width + 2 * MARGIN, padding: MARGIN }}
      >
        {ordered.map((card) => {
          const onClose = () => close(card.key);
          return (
            <div
              key={card.key}
              id={`card-${card.key}`}
              data-swipe={canSwipe(card) ? card.key : undefined}
              className="rounded-xl shadow-[0_3px_12px_rgb(0_0_0/0.3)] transition duration-200 ease-out motion-reduce:transition-none starting:scale-95 starting:opacity-0"
            >
              {card.kind === "capture" && (
                <CaptureCard
                  record={card.record}
                  width={width}
                  seconds={settings.thumbnailSeconds}
                  onClose={onClose}
                />
              )}
              {card.kind === "notice" && (
                <NoticeCard
                  text={card.text}
                  passing={card.passing}
                  onClose={onClose}
                />
              )}
              {card.kind === "text" && (
                <TextCard
                  found={card.found}
                  copied={card.copied}
                  onClose={onClose}
                />
              )}
            </div>
          );
        })}
      </div>
    </main>
  );
}

function close(key: number) {
  void invoke("close_thumbnail", { key });
}

/** Closing a capture that history does not hold deletes it, which a swipe can do by accident. */
function canSwipe(card: Card): boolean {
  return card.kind !== "capture" || card.record.kept;
}
