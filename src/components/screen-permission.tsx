import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { Button } from "@/components/button";

/** Shows nothing once Flick can record the screen. */
export function ScreenPermission() {
  const [granted, setGranted] = useState(true);

  useEffect(() => {
    function check() {
      void invoke<boolean>("has_screen_permission").then(setGranted);
    }
    check();
    window.addEventListener("focus", check);
    return () => window.removeEventListener("focus", check);
  }, []);

  if (granted) return null;
  return (
    <section
      role="alert"
      className="mx-auto mt-6 max-w-lg rounded-lg border bg-card p-4 text-sm"
    >
      <h2 className="font-semibold">Flick can't see the screen yet</h2>
      <p className="mt-1 text-muted-foreground">
        Turn on Flick under Screen &amp; System Audio Recording in System
        Settings, then restart Flick.
      </p>
      <div className="mt-3 flex gap-2">
        <Button
          variant="primary"
          onClick={() => void invoke("request_screen_permission")}
        >
          Open System Settings
        </Button>
        <Button onClick={() => void invoke("restart")}>Restart Flick</Button>
      </div>
    </section>
  );
}
