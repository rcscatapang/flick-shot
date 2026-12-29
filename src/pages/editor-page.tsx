import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import { Editor } from "@/components/editor/editor";
import { createDocument, type Document } from "@/lib/editor/document";
import { loadImage } from "@/lib/editor/images";
import { parseDocument } from "@/lib/editor/parse";
import type { CaptureRecord } from "@/lib/library";

interface Loaded {
  record: CaptureRecord;
  image: HTMLImageElement;
  document: Document;
}

async function load(id: number): Promise<Loaded> {
  const [opened, png] = await Promise.all([
    invoke<{ record: CaptureRecord; document: string | null }>("load_edit", { id }),
    invoke<ArrayBuffer>("original_picture", { id }),
  ]);
  const image = await loadImage(URL.createObjectURL(new Blob([png])));
  const size = { width: image.naturalWidth, height: image.naturalHeight };
  const document = opened.document
    ? parseDocument(opened.document, size)
    : createDocument(size);
  await Promise.all(
    document.annotations.map((annotation) =>
      annotation.kind === "image" ? loadImage(annotation.source) : null,
    ),
  );
  return { record: opened.record, image, document };
}

/** The label of the window ends with the id of the capture: `editor-7`. */
export default function EditorPage() {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const id = Number(getCurrentWebviewWindow().label.split("-")[1]);
    load(id).then(setLoaded, (reason: unknown) => setError(String(reason)));
  }, []);

  if (error) {
    return (
      <p role="alert" className="flex h-screen items-center justify-center bg-background text-sm">
        {error}
      </p>
    );
  }
  return loaded && <Editor {...loaded} />;
}
