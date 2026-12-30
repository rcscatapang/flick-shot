import { useEffect, useState, type RefObject } from "react";

import { CaptureItem, itemId } from "@/components/history/capture-item";
import { ROW_HEIGHT, type rowsOf } from "@/lib/grid";

/** How far outside the view a row is ready, in points. */
const SPARE = 2 * ROW_HEIGHT;
/** Scrolling renders again after each step of this many points. */
const STEP = 64;

type ItemProps = React.ComponentProps<typeof CaptureItem>;

interface Props extends Pick<
  ItemProps,
  "onPress" | "onOpen" | "onMenu" | "onError"
> {
  ref: RefObject<HTMLDivElement | null>;
  layout: ReturnType<typeof rowsOf>;
  columns: number;
  /** Of the view, in points. */
  height: number;
  /** The part of the view at the top that the toolbar covers. */
  covered: number;
  selected: number[];
  /** A click between the captures. */
  onClear: () => void;
}

/** Holds only the rows that are visible, so a long history stays fast. */
export function CaptureGrid({
  ref,
  layout,
  columns,
  height,
  covered,
  selected,
  onClear,
  ...events
}: Props) {
  const [scrolled, setScrolled] = useState(0);
  const only = selected.length === 1 ? selected[0] : null;
  const chosenRow = layout.rows.find(
    (row) =>
      row.kind === "captures" && row.captures.some(({ id }) => id === only),
  );
  const chosenTop = chosenRow?.top;

  // The row of a capture that the keys reach may not be on the page yet.
  useEffect(() => {
    const view = ref.current;
    if (!view || chosenTop === undefined) return;
    const bottom = covered + chosenTop + ROW_HEIGHT - view.clientHeight;
    if (view.scrollTop > chosenTop) view.scrollTop = chosenTop;
    else if (view.scrollTop < bottom) view.scrollTop = bottom;
  }, [ref, chosenTop, covered]);

  const visible = layout.rows.filter(
    ({ top }) =>
      top > scrolled - SPARE - ROW_HEIGHT && top < scrolled + height + SPARE,
  );

  return (
    <div
      ref={ref}
      role="listbox"
      aria-label="Captures"
      aria-multiselectable
      aria-activedescendant={only === null ? undefined : itemId(only)}
      tabIndex={0}
      className="absolute inset-0 overflow-y-auto px-3 outline-none"
      style={{ paddingTop: covered }}
      onScroll={(event) =>
        setScrolled(Math.floor(event.currentTarget.scrollTop / STEP) * STEP)
      }
      onMouseDown={(event) => {
        const { target } = event;
        const isItem =
          target instanceof Element && target.closest("[role=option]");
        if (!isItem) onClear();
      }}
    >
      <div className="relative" style={{ height: layout.height }}>
        {visible.map((row) =>
          row.kind === "title" ? (
            <h2
              key={row.top}
              className="absolute inset-x-1.5 border-b pt-4 pb-1.5 text-xs font-semibold text-muted-foreground"
              style={{ top: row.top }}
            >
              {row.title}
            </h2>
          ) : (
            <div
              key={row.top}
              role="presentation"
              className="absolute inset-x-0 grid gap-x-1.5 pt-2"
              style={{
                top: row.top,
                gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
              }}
            >
              {row.captures.map((capture) => (
                <CaptureItem
                  key={capture.id}
                  capture={capture}
                  selected={selected.includes(capture.id)}
                  {...events}
                />
              ))}
            </div>
          ),
        )}
      </div>
    </div>
  );
}
