import type { ComponentProps, ReactNode } from "react";

import { Icon } from "@/components/icon";
import { cn } from "@/lib/utils";

/** Buttons that belong together share one capsule, as in the toolbars of macOS. */
export function ToolbarGroup({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <div
      role="group"
      aria-label={label}
      className="flex h-9 shrink-0 items-center glass rounded-full p-0.5"
    >
      {children}
    </div>
  );
}

interface Props extends Omit<ComponentProps<"button">, "children"> {
  icon: string;
  label: string;
  /** As menus show them, such as `⌘C`. */
  keys?: string;
  /** The last use worked. */
  done?: boolean;
}

export function ToolbarButton({
  icon,
  label,
  keys,
  done,
  className,
  ...props
}: Props) {
  return (
    <button
      type="button"
      aria-label={label}
      title={keys ? `${label} (${keys})` : label}
      className={cn(
        "flex h-8 w-9 items-center justify-center rounded-full outline-none hover:bg-fill focus-visible:ring-3 focus-visible:ring-ring/50 active:bg-fill-strong disabled:pointer-events-none disabled:opacity-30",
        className,
      )}
      {...props}
    >
      <Icon name={done ? "checkmark" : icon} size={15} />
    </button>
  );
}
