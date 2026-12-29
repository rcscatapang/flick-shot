import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";

import icon from "@/assets/flick-icon.svg";

export default function App() {
  const [version, setVersion] = useState("");

  useEffect(() => {
    void getVersion().then(setVersion);
  }, []);

  return (
    <main className="flex h-screen flex-col items-center justify-center gap-1">
      <img src={icon} alt="" className="mb-2 size-24" />
      <h1 className="text-lg font-semibold">Flick</h1>
      <p className="h-5 text-sm text-muted-foreground">
        {version && `Version ${version}`}
      </p>
    </main>
  );
}
