import { useEffect, useRef, useState } from "react";

import type { Annotation, Document } from "@/lib/editor/document";
import { visibleArea } from "@/lib/editor/document";
import { FONTS, sizeOf } from "@/lib/editor/sizes";
import {
  contrastOf,
  fontOf,
  LINE_HEIGHT,
  measureText,
  paddingOf,
} from "@/lib/editor/text";

type Text = Extract<Annotation, { kind: "text" }>;

interface Props {
  annotation: Text;
  document: Document;
  scale: number;
  zoom: number;
  /** Gets the text when the person leaves the field. */
  onDone: (annotation: Text) => void;
}

/** Edits text in the place and look that it has in the image. */
export function TextInput({
  annotation,
  document,
  scale,
  zoom,
  onDone,
}: Props) {
  const [text, setText] = useState(annotation.text);
  const input = useRef<HTMLTextAreaElement>(null);
  const { style, color, size, area } = annotation;
  const needed = measureText(text || " ", { style, size }, scale);
  const font = sizeOf(FONTS, size, scale) * zoom;
  const visible = visibleArea(document);

  useEffect(() => input.current?.select(), []);

  return (
    <textarea
      ref={input}
      aria-label="Text"
      autoFocus
      value={text}
      wrap="off"
      spellCheck={false}
      onChange={(event) => setText(event.target.value)}
      onPointerDown={(event) => event.stopPropagation()}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (
          event.key === "Escape" ||
          (event.key === "Enter" && event.metaKey)
        ) {
          event.currentTarget.blur();
        }
      }}
      onBlur={() =>
        onDone({ ...annotation, text, area: { ...area, ...needed } })
      }
      className="absolute resize-none overflow-hidden rounded-sm bg-transparent outline outline-primary"
      style={{
        left: (area.x - visible.x) * zoom,
        top: (area.y - visible.y) * zoom,
        width: needed.width * zoom + 4,
        height: needed.height * zoom + 4,
        padding: font * paddingOf(style),
        font: fontOf(font),
        lineHeight: LINE_HEIGHT,
        color: style === "label" ? contrastOf(color) : color,
        background: style === "label" ? color : undefined,
      }}
    />
  );
}
