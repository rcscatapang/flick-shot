import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { CaptureCard } from "@/components/thumbnails/capture-card";
import { NoticeCard } from "@/components/thumbnails/notice-card";
import { usePresets } from "@/hooks/use-presets";
import { TextCard } from "@/components/thumbnails/text-card";
import { useSettings } from "@/hooks/use-settings";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import type { Card } from "@/lib/library";
import { nextPaint } from "@/lib/next-paint";

/** In points. */
const WIDTHS = { small: 170, medium: 210, large: 290 };

export default function ThumbnailsPage() {
  const [cards, setCards] = useState<Card[]>([]);
  const settings = useSettings();
  const list = useRef<HTMLDivElement>(null);
  usePresets();
  const newest = cards.at(-1)?.key;

  useTauriEvent<Card[]>("thumbnails-changed", setCards);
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
    <main className="h-screen overflow-y-auto [scrollbar-width:none]">
      <div ref={list} className="flex flex-col gap-2" style={{ width }}>
        {ordered.map((card) => {
          const close = () => void invoke("close_thumbnail", { key: card.key });
          return (
            <div key={card.key} id={`card-${card.key}`}>
              {card.kind === "capture" && (
                <CaptureCard
                  record={card.record}
                  width={width}
                  seconds={settings.thumbnailSeconds}
                  onClose={close}
                />
              )}
              {card.kind === "notice" && (
                <NoticeCard text={card.text} onClose={close} />
              )}
              {card.kind === "text" && (
                <TextCard
                  found={card.found}
                  copied={card.copied}
                  onClose={close}
                />
              )}
            </div>
          );
        })}
      </div>
    </main>
  );
}
