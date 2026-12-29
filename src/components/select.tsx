import type { ComponentProps } from "react";

import { Icon } from "@/components/icon";
import { cn } from "@/lib/utils";

/** A pop-up button. macOS draws the menu that it opens. */
export function Select({ className, ...props }: ComponentProps<"select">) {
  return (
    <span className="relative inline-flex items-center">
      <select
        className={cn(
          "h-7 max-w-52 cursor-default appearance-none rounded-full bg-fill pr-7 pl-3 text-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50 active:bg-fill-strong",
          className,
        )}
        {...props}
      />
      <Icon
        name="chevron.up.chevron.down"
        size={9}
        className="pointer-events-none absolute right-2.5 text-muted-foreground"
      />
    </span>
  );
}
