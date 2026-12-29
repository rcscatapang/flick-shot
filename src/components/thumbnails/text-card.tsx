import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { Button } from "@/components/button";
import { Icon } from "@/components/icon";
import { SmallButton } from "@/components/thumbnails/small-button";
import { useAutoClose } from "@/components/thumbnails/use-auto-close";
import type { Found } from "@/lib/library";

/** The text is on the clipboard already, so the card closes by itself. */
const SECONDS = 12;

interface Props {
  found: Found;
  /** What is on the clipboard. */
  copied: string;
  onClose: () => void;
}

export function TextCard({ found, copied, onClose }: Props) {
  const [current, setCurrent] = useState(copied);
  const [error, setError] = useState<string | null>(null);

  useAutoClose(SECONDS, false, onClose);

  function run(command: string, args: Record<string, unknown>) {
    return invoke(command, args).then(
      () => setError(null),
      (reason: unknown) => setError(String(reason)),
    );
  }

  const text = {
    Lines: found.lines.join("\n"),
    "One line": found.lines.join(" "),
    Code: found.codes.join("\n"),
  };
  const others = Object.entries(text).filter(
    ([, value], index, all) =>
      value !== "" &&
      value !== current &&
      all.findIndex(([, other]) => other === value) === index,
  );
  const links = found.codes.filter((code) => /^https?:\/\//i.test(code));

  return (
    <article
      data-card
      className="rounded-xl bg-popover text-xs text-popover-foreground shadow-[inset_0_0_0_0.5px_var(--border)]"
    >
      <header className="flex items-center gap-2 p-2 pb-0 pl-2.5">
        <Icon name="checkmark.circle.fill" size={13} className="text-primary" />
        <h2 className="flex-1 font-semibold">Text Copied</h2>
        <SmallButton icon="xmark" label="Close" onClick={onClose} />
      </header>
      <p className="max-h-32 overflow-y-auto px-2.5 pt-1 pb-2.5 break-words whitespace-pre-wrap text-muted-foreground">
        {current}
      </p>
      {error && (
        <p role="alert" className="px-2 pb-2 text-destructive">
          {error}
        </p>
      )}
      {(others.length > 0 || links.length > 0) && (
        <div className="flex flex-wrap gap-1.5 p-2 pt-0">
          {others.map(([name, value]) => (
            <Button
              key={name}
              className="h-6 px-2.5 text-xs pointed:bg-fill-strong"
              onClick={() =>
                void run("copy_text", { text: value }).then(() =>
                  setCurrent(value),
                )
              }
            >
              Copy as {name.toLowerCase()}
            </Button>
          ))}
          {links.map((link) => (
            <Button
              key={link}
              className="h-6 max-w-full px-2.5 text-xs pointed:bg-fill-strong"
              title={link}
              onClick={() => void run("open_link", { link })}
            >
              <span className="truncate">Open {link}</span>
            </Button>
          ))}
        </div>
      )}
    </article>
  );
}
