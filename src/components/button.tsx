import type { ComponentProps } from "react";

import { cn } from "@/lib/utils";

const VARIANTS = {
  primary:
    "bg-primary text-primary-foreground active:brightness-90 behind:bg-fill behind:text-foreground",
  secondary: "bg-fill active:bg-fill-strong",
  ghost: "hover:bg-fill active:bg-fill-strong",
};

interface Props extends ComponentProps<"button"> {
  variant?: keyof typeof VARIANTS;
}

export function Button({ variant = "secondary", className, ...props }: Props) {
  return (
    <button
      type="button"
      className={cn(
        "inline-flex h-7 items-center justify-center gap-1.5 rounded-full px-3.5 text-sm whitespace-nowrap outline-none focus-visible:ring-3 focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-35",
        VARIANTS[variant],
        className,
      )}
      {...props}
    />
  );
}
