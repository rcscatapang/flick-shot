import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { Button } from "@/components/button";
import { Icon } from "@/components/icon";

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
      className="mx-4 mb-2 flex items-center gap-3.5 rounded-2xl bg-group p-3.5 shadow-[inset_0_0_0_0.5px_var(--border)]"
    >
      <Icon
        name="rectangle.badge.person.crop"
        size={24}
        className="mx-1 text-primary"
      />
      <div className="min-w-0 flex-1">
        <h2 className="font-semibold">Flick can't see the screen yet</h2>
        <p className="mt-0.5 text-xs text-muted-foreground">
          Turn on Flick under Screen &amp; System Audio Recording in System
          Settings, then restart Flick.
        </p>
      </div>
      <Button onClick={() => void invoke("restart")}>Restart</Button>
      <Button
        variant="primary"
        onClick={() => void invoke("request_screen_permission")}
      >
        Open Settings…
      </Button>
    </section>
  );
}
