import type { ComponentProps } from "react";

import { Icon } from "@/components/icon";
import { cn } from "@/lib/utils";

interface Props extends Omit<ComponentProps<"button">, "children"> {
  icon: string;
  label: string;
}

/** A round button on a card. */
export function SmallButton({ icon, label, className, ...props }: Props) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={cn(
        "flex size-6 shrink-0 items-center justify-center rounded-full pointed:bg-fill-strong",
        className,
      )}
      {...props}
    >
      <Icon name={icon} size={11} />
    </button>
  );
}
