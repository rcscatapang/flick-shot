import { Icon } from "@/components/icon";
import { SmallButton } from "@/components/thumbnails/small-button";
import { useAutoClose } from "@/components/thumbnails/use-auto-close";
import { cn } from "@/lib/utils";

const SECONDS = 10;

interface Props {
  text: string;
  /** Closes by itself. An error stays, because a person can be away. */
  passing: boolean;
  onClose: () => void;
}

export function NoticeCard({ text, passing, onClose }: Props) {
  useAutoClose(passing ? SECONDS : null, false, onClose);

  return (
    <article
      data-card
      role="alert"
      className="flex items-start gap-2 rounded-xl bg-popover p-2 pl-2.5 text-xs text-popover-foreground shadow-[inset_0_0_0_0.5px_var(--border)]"
    >
      <Icon
        name={passing ? "info.circle.fill" : "exclamationmark.triangle.fill"}
        size={13}
        className={cn(
          "relative top-1",
          passing ? "text-primary" : "text-amber-500",
        )}
      />
      <p className="min-w-0 flex-1 py-1 wrap-anywhere">{text}</p>
      <SmallButton icon="xmark" label="Close" onClick={onClose} />
    </article>
  );
}
