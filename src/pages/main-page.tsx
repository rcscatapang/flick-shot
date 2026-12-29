import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";

import icon from "@/assets/flick-icon.svg";
import { ScreenPermission } from "@/components/screen-permission";

export default function MainPage() {
  const [version, setVersion] = useState("");

  useEffect(() => {
    void getVersion().then(setVersion);
  }, []);

  return (
    <main className="flex h-screen flex-col items-center justify-center gap-1 bg-background">
      <img src={icon} alt="" className="mb-2 size-24" />
      <h1 className="text-lg font-semibold">Flick</h1>
      <p className="mb-4 h-5 text-sm text-muted-foreground">
        {version && `Version ${version}`}
      </p>
      <ScreenPermission />
    </main>
  );
}
