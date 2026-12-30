import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";

import lockupDark from "@/assets/flick-lockup-dark.svg";
import lockupLight from "@/assets/flick-lockup-light.svg";

export default function AboutPage() {
  const [version, setVersion] = useState("");

  useEffect(() => {
    getVersion().then(setVersion, (error) => setVersion(String(error)));
  }, []);

  return (
    <main
      data-tauri-drag-region
      className="flex h-screen flex-col px-6 pt-13 pb-6 text-center"
    >
      <h1
        data-tauri-drag-region="deep"
        className="flex flex-1 items-center justify-center"
      >
        <picture>
          <source media="(prefers-color-scheme: dark)" srcSet={lockupDark} />
          <img
            src={lockupLight}
            alt="Flick"
            draggable={false}
            className="h-12"
          />
        </picture>
      </h1>
      <p className="pb-5 text-muted-foreground">
        A local screenshot utility for macOS.
      </p>
      <p className="flex justify-between rounded-[10px] bg-fill px-3 py-2">
        <span className="text-muted-foreground">Version</span>
        <span className="select-text">{version}</span>
      </p>
    </main>
  );
}
