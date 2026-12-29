import { memo, type MouseEvent } from "react";

import { Icon } from "@/components/icon";
import { useDragOut } from "@/hooks/use-drag-out";
import { usePreview } from "@/hooks/use-preview";
import type { CaptureRecord } from "@/lib/library";
import { cn } from "@/lib/utils";

/** In milliseconds. */
const PREVIEW_DELAY = 80;

const TIME = new Intl.DateTimeFormat(undefined, { timeStyle: "short" });
const DAY = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "short",
});

/** The element of a capture, which the list names as the active one. */
export const itemId = (id: number) => `capture-${id}`;

interface Props {
  capture: CaptureRecord;
  selected: boolean;
  onPress: (event: MouseEvent, id: number) => void;
  onOpen: (id: number) => void;
  onMenu: (id: number) => void;
  onError: (message: string) => void;
}

/** Scrolling and selecting render only the items that change. */
export const CaptureItem = memo(function CaptureItem({
  capture,
  selected,
  onPress,
  onOpen,
  onMenu,
  onError,
}: Props) {
  const { id, width, height, takenAt, redacted } = capture;
  const preview = usePreview(capture, PREVIEW_DELAY);
  const drag = useDragOut(id, { onError });
  const isToday =
    new Date(takenAt).toDateString() === new Date().toDateString();
  const time = TIME.format(takenAt);

  return (
    <div
      id={itemId(id)}
      role="option"
      aria-selected={selected}
      className="flex flex-col items-center"
      onMouseDown={(event) => event.button === 0 && onPress(event, id)}
      onDoubleClick={() => onOpen(id)}
      onContextMenu={(event) => {
        event.preventDefault();
        onMenu(id);
      }}
      {...drag}
    >
      <div
        className={cn(
          "flex h-34 w-full items-center justify-center rounded-xl p-2.5",
          selected && "bg-fill-strong",
        )}
      >
        {preview && (
          <img
            src={preview}
            alt=""
            draggable={false}
            className="max-h-full min-h-1 max-w-full min-w-1 rounded-md object-contain shadow-[0_0_0_0.5px_var(--border),0_2px_6px_rgb(0_0_0/0.18)]"
          />
        )}
      </div>
      <p
        className={cn(
          "mt-1.5 flex max-w-full items-center gap-1.5 rounded-md px-1.5 py-0.5",
          selected &&
            "bg-primary text-primary-foreground behind:bg-fill-strong behind:text-foreground",
        )}
      >
        <span className="truncate">
          {isToday ? time : `${DAY.format(takenAt)}, ${time}`}
        </span>
        {redacted && (
          <span
            role="img"
            aria-label="Holds the original"
            title="Flick still stores the original without redactions. Delete the capture to remove it."
            className="flex"
          >
            <Icon name="eye.trianglebadge.exclamationmark" size={11} />
          </span>
        )}
      </p>
      <p className="text-xs text-muted-foreground tabular-nums">
        {width} × {height}
      </p>
    </div>
  );
});
