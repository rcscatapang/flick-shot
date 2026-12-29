import { invoke } from "@tauri-apps/api/core";

import { Icon } from "@/components/icon";
import {
  KIND_ICONS,
  KIND_NAMES,
  type CaptureRecord,
  type Kinds,
} from "@/lib/library";
import { cn } from "@/lib/utils";

interface Props {
  captures: CaptureRecord[];
  kind: Kinds;
  onChange: (kind: Kinds) => void;
}

export function Sidebar({ captures, kind, onChange }: Props) {
  function count(name: Kinds) {
    if (name === "all") return captures.length;
    return captures.filter(({ mode }) => mode === name).length;
  }

  return (
    // macOS draws its sidebar material below the page. The shadow covers it
    // everywhere except inside the panel.
    <div className="w-56 shrink-0 overflow-hidden p-2">
      <nav
        aria-label="Captures"
        className="flex h-full flex-col rounded-[18px] px-2.5 pb-2.5 shadow-[inset_0_0_0_0.5px_var(--border),0_0_0_2rem_var(--background)]"
      >
        <div data-tauri-drag-region className="h-13 shrink-0" />
        <h2 className="px-2 pb-1 text-xs font-semibold text-muted-foreground">
          Library
        </h2>
        {(Object.keys(KIND_NAMES) as Kinds[]).map((name) => (
          <button
            key={name}
            type="button"
            aria-current={kind === name ? "page" : undefined}
            onClick={() => onChange(name)}
            className={cn(
              "flex h-8 shrink-0 items-center gap-2.5 rounded-[10px] px-2.5 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
              kind === name && "bg-fill-strong",
            )}
          >
            <Icon
              name={KIND_ICONS[name]}
              size={14}
              className="text-primary behind:text-muted-foreground"
            />
            <span className="flex-1 truncate">{KIND_NAMES[name]}</span>
            <span className="text-xs text-muted-foreground tabular-nums">
              {count(name) || ""}
            </span>
          </button>
        ))}
        <span data-tauri-drag-region className="flex-1" />
        <button
          type="button"
          title="Settings (⌘,)"
          onClick={() => void invoke("open_settings")}
          className="flex h-8 shrink-0 items-center gap-2.5 rounded-[10px] px-2.5 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/50 active:bg-fill"
        >
          <Icon name="gearshape" size={14} className="text-muted-foreground" />
          Settings…
        </button>
      </nav>
    </div>
  );
}
