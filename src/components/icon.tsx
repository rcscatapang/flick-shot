import { cn } from "@/lib/utils";

/** The square around a symbol, as `symbols.rs` draws it. */
const ROOM = 1.5;

interface Props {
  /** A name from the SF Symbols app, such as `doc.on.doc`. */
  name: string;
  /** In points, like the size of the text next to it. */
  size?: number;
  className?: string;
}

/** An SF Symbol in the color of the text. The control around it has the label. */
export function Icon({ name, size = 14, className }: Props) {
  const side = size * ROOM;
  // The square is larger than the symbol, and must not push the text away.
  const margin = (size - side) / 2;
  return (
    <span
      aria-hidden
      className={cn("inline-block shrink-0 bg-current", className)}
      style={{
        width: side,
        height: side,
        margin,
        mask: `url("symbol://localhost/${name}?size=${size}") center / contain no-repeat`,
      }}
    />
  );
}
