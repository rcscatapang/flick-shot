import { cn } from "@/lib/utils";

interface Props<T extends string> {
  label: string;
  value: T;
  options: Record<T, string>;
  onChange: (value: T) => void;
}

/** A segmented control. */
export function Options<T extends string>({
  label,
  value,
  options,
  onChange,
}: Props<T>) {
  return (
    <div
      role="group"
      aria-label={label}
      className="flex rounded-full bg-fill p-0.5"
    >
      {Object.entries<string>(options).map(([name, text]) => (
        <button
          key={name}
          type="button"
          aria-pressed={name === value}
          onClick={() => onChange(name as T)}
          className={cn(
            "h-6 min-w-8 rounded-full px-2.5 text-xs outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
            name === value
              ? "bg-raised font-medium shadow-[0_1px_2px_rgb(0_0_0/0.15)]"
              : "active:bg-fill",
          )}
        >
          {text}
        </button>
      ))}
    </div>
  );
}
