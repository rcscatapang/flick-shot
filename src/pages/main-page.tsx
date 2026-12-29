import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { HistoryView } from "@/components/history/history-view";
import { Sidebar } from "@/components/main/sidebar";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import type { CaptureRecord, Kinds } from "@/lib/library";

export default function MainPage() {
  const [captures, setCaptures] = useState<CaptureRecord[] | null>(null);
  const [kind, setKind] = useState<Kinds>("all");
  const [error, setError] = useState<string | null>(null);

  function load() {
    invoke<CaptureRecord[]>("list_captures").then(
      setCaptures,
      (reason: unknown) => setError(String(reason)),
    );
  }
  useTauriEvent("history-changed", load);
  useEffect(load, []);

  return (
    <main className="flex h-screen">
      <Sidebar captures={captures ?? []} kind={kind} onChange={setKind} />
      {/* Another kind starts at the top with nothing selected. */}
      <HistoryView
        key={kind}
        kind={kind}
        captures={captures}
        error={error}
        onError={setError}
      />
    </main>
  );
}
