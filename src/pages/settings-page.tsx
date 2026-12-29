import { useState } from "react";

import { Icon } from "@/components/icon";
import {
  PAGES,
  SettingsView,
  type Page,
} from "@/components/settings/settings-view";
import { cn } from "@/lib/utils";

export default function SettingsPage() {
  const [page, setPage] = useState<Page>("general");

  return (
    <main className="flex h-screen flex-col">
      <header data-tauri-drag-region="deep" className="shrink-0">
        <h1 className="flex h-13 items-center justify-center font-semibold">
          {PAGES[page].name}
        </h1>
        <nav
          aria-label="Settings"
          className="flex justify-center gap-1 px-5 pb-3"
        >
          {(Object.keys(PAGES) as Page[]).map((name) => (
            <button
              key={name}
              type="button"
              aria-current={page === name ? "page" : undefined}
              onClick={() => setPage(name)}
              className={cn(
                "flex h-13 min-w-20 flex-col items-center justify-center gap-1.5 rounded-xl px-3 text-xs outline-none focus-visible:ring-3 focus-visible:ring-ring/50 active:bg-fill",
                page === name
                  ? "bg-fill text-primary behind:text-foreground"
                  : "text-muted-foreground",
              )}
            >
              <Icon name={PAGES[name].icon} size={18} />
              {PAGES[name].name}
            </button>
          ))}
        </nav>
      </header>
      <SettingsView page={page} />
    </main>
  );
}
