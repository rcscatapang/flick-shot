import { useId, type ReactNode } from "react";

import { Select } from "@/components/select";
import { cn } from "@/lib/utils";

export function Group({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="mb-5">
      <h2 className="mb-2 px-3 font-semibold">{title}</h2>
      <div className="rounded-xl bg-group shadow-[inset_0_0_0_0.5px_var(--border)] [&>*+*]:before:absolute [&>*+*]:before:inset-x-3 [&>*+*]:before:top-0 [&>*+*]:before:border-t [&>*+*]:before:border-border">
        {children}
      </div>
    </section>
  );
}

interface RowProps {
  label: string;
  hint?: string;
  /** Names the control for a screen reader. */
  htmlFor?: string;
  error?: string | null;
  children: ReactNode;
}

export function Row({ label, hint, htmlFor, error, children }: RowProps) {
  return (
    <div className="relative flex min-h-10 items-center justify-between gap-6 px-3 py-1.5">
      <div className="min-w-0">
        <label htmlFor={htmlFor}>{label}</label>
        {hint && (
          <p className="text-xs wrap-anywhere text-muted-foreground">{hint}</p>
        )}
        {error && (
          <p role="alert" className="text-xs text-destructive">
            {error}
          </p>
        )}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

interface ToggleProps {
  label: string;
  hint?: string;
  error?: string | null;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

export function Toggle({ label, hint, error, checked, onChange }: ToggleProps) {
  const id = useId();
  return (
    <Row label={label} hint={hint} htmlFor={id} error={error}>
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
        className={cn(
          "h-5 w-10 rounded-full p-0.5 transition-colors duration-150 outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
          checked ? "bg-primary behind:bg-fill-strong" : "bg-fill-strong",
        )}
      >
        <span
          className={cn(
            "block h-4 w-6 rounded-full bg-white shadow-[0_1px_2px_rgb(0_0_0/0.25)] transition-transform duration-150 ease-out",
            checked && "translate-x-3",
          )}
        />
      </button>
    </Row>
  );
}

interface ChoiceProps<T extends string> {
  label: string;
  hint?: string;
  value: T;
  options: Record<T, string>;
  onChange: (value: T) => void;
}

export function Choice<T extends string>({
  label,
  hint,
  value,
  options,
  onChange,
}: ChoiceProps<T>) {
  const id = useId();
  return (
    <Row label={label} hint={hint} htmlFor={id}>
      <Select
        id={id}
        value={value}
        onChange={(event) => onChange(event.target.value as T)}
      >
        {Object.entries<string>(options).map(([name, text]) => (
          <option key={name} value={name}>
            {text}
          </option>
        ))}
      </Select>
    </Row>
  );
}
