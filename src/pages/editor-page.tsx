import { useEffect, useState } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import { Editor } from "@/components/editor/editor";
import { openCapture, type OpenCapture } from "@/lib/editor/open";

/** The label of the window ends with the id of the capture: `editor-7`. */
export default function EditorPage() {
  const [opened, setOpened] = useState<OpenCapture | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const id = Number(getCurrentWebviewWindow().label.split("-")[1]);
    openCapture(id).then(setOpened, (reason: unknown) =>
      setError(String(reason)),
    );
  }, []);

  if (error) {
    return (
      <p
        role="alert"
        className="flex h-screen items-center justify-center bg-background text-sm"
      >
        {error}
      </p>
    );
  }
  return opened && <Editor {...opened} />;
}
