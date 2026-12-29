import { X } from "lucide-react";

import { useAutoClose } from "@/components/thumbnails/use-auto-close";

/** A notice has nothing to use later, so it always closes by itself. */
const SECONDS = 10;

export function NoticeCard({
  text,
  onClose,
}: {
  text: string;
  onClose: () => void;
}) {
  useAutoClose(SECONDS, false, onClose);

  return (
    <article
      role="alert"
      className="flex items-start gap-1 rounded-lg border bg-popover p-2 text-xs text-popover-foreground"
    >
      <p className="min-w-0 flex-1 py-0.5 break-words">{text}</p>
      <button
        type="button"
        aria-label="Close"
        onClick={onClose}
        className="flex size-5 shrink-0 items-center justify-center rounded-sm text-muted-foreground hover:bg-accent [&_svg]:size-3.5"
      >
        <X />
      </button>
    </article>
  );
}
