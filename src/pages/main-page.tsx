import { useState } from "react";

import { HistoryView } from "@/components/history/history-view";
import { ScreenPermission } from "@/components/screen-permission";
import { SettingsView } from "@/components/settings/settings-view";
import { cn } from "@/lib/utils";

const VIEWS = { history: HistoryView, settings: SettingsView };
const NAMES = { history: "History", settings: "Settings" };

type View = keyof typeof VIEWS;

export default function MainPage() {
  const [view, setView] = useState<View>("history");
  const Content = VIEWS[view];

  return (
    <main className="flex h-screen flex-col bg-background">
      <nav
        aria-label="Views"
        className="flex justify-center gap-1 border-b p-2"
      >
        {(Object.keys(VIEWS) as View[]).map((name) => (
          <button
            key={name}
            type="button"
            aria-current={view === name ? "page" : undefined}
            onClick={() => setView(name)}
            className={cn(
              "h-7 rounded-md px-3 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring",
              view === name ? "bg-accent font-medium" : "text-muted-foreground",
            )}
          >
            {NAMES[name]}
          </button>
        ))}
      </nav>
      <ScreenPermission />
      <Content />
    </main>
  );
}
