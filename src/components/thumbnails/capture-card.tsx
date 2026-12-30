import { useState, type MouseEvent } from "react";
import { invoke } from "@tauri-apps/api/core";

import { SmallButton } from "@/components/thumbnails/small-button";
import { useAutoClose } from "@/components/thumbnails/use-auto-close";
import { useDragOut } from "@/hooks/use-drag-out";
import { usePreview } from "@/hooks/use-preview";
import type { CaptureRecord } from "@/lib/library";
import { cn } from "@/lib/utils";

/** The lowest card that has room for its buttons, in points. */
const MIN_HEIGHT = 104;
/** How long a button says that it worked, in milliseconds. */
const DONE_TIME = 1200;

const COMMANDS = {
  copy: "copy_capture",
  save: "save_capture",
  text: "copy_capture_text",
};
type Command = keyof typeof COMMANDS;

interface Props {
  record: CaptureRecord;
  /** In points. */
  width: number;
  seconds: number | null;
  onClose: () => void;
}

/** The picture alone, until the pointer is on it. */
export function CaptureCard({ record, width, seconds, onClose }: Props) {
  const { id } = record;
  const [dragging, setDragging] = useState(false);
  const [done, setDone] = useState<Command | null>(null);
  const [error, setError] = useState<string | null>(null);
  const preview = usePreview(record, 0);
  const drag = useDragOut(id, {
    onUsed: onClose,
    onDragging: setDragging,
    onClick: open,
    onError: setError,
  });

  // Closing a capture that history does not hold deletes it.
  useAutoClose(record.kept ? seconds : null, dragging, onClose);

  /** Returns whether the command worked. */
  async function call(command: string): Promise<boolean> {
    try {
      await invoke(command, { id });
      setError(null);
      return true;
    } catch (reason) {
      setError(String(reason));
      return false;
    }
  }

  async function run(command: Command) {
    if (!(await call(COMMANDS[command]))) return;
    setDone(command);
    setTimeout(() => setDone(null), DONE_TIME);
  }

  function open({ target, detail }: MouseEvent) {
    const isOnControl =
      target instanceof Element && target.closest("button, [role=alert]");
    // The second click of a double-click has nothing left to do.
    if (!isOnControl && detail <= 1) void call("open_editor");
  }

  async function pin() {
    if (await call("pin_capture")) onClose();
  }

  const wanted = (width * record.height) / record.width;
  const height = Math.round(
    Math.min(Math.max(wanted, MIN_HEIGHT), width * 0.75),
  );

  return (
    <article
      data-card
      className="group relative flex items-center justify-center glass overflow-hidden rounded-xl"
      style={{ width, height }}
      {...drag}
    >
      {preview && (
        <img
          src={preview}
          alt="The capture"
          draggable={false}
          className="max-h-full min-h-1 max-w-full min-w-1 object-contain"
        />
      )}
      <div className="absolute inset-0 flex flex-col items-center justify-center gap-1.5 bg-black/45 text-white opacity-0 transition-opacity duration-150 group-data-pointed:opacity-100 motion-reduce:transition-none">
        <MainButton onClick={() => void run("copy")}>
          {done === "copy" ? "Copied" : "Copy"}
        </MainButton>
        <MainButton onClick={() => void run("save")}>
          {done === "save" ? "Saved" : "Save"}
        </MainButton>
        <CornerButton
          icon="xmark"
          label="Close"
          className="top-1.5 left-1.5"
          onClick={onClose}
        />
        <CornerButton
          icon="pin.fill"
          label="Pin to the screen"
          className="top-1.5 right-1.5"
          onClick={() => void pin()}
        />
        <CornerButton
          icon="pencil"
          label="Annotate"
          className="bottom-1.5 left-1.5"
          onClick={() => void call("open_editor")}
        />
        <CornerButton
          icon={done === "text" ? "checkmark" : "text.viewfinder"}
          label="Copy text"
          className="right-1.5 bottom-1.5"
          onClick={() => void run("text")}
        />
      </div>
      {error && (
        <div
          role="alert"
          className="absolute inset-0 flex items-start gap-1 overflow-y-auto bg-popover p-2 text-xs text-destructive"
        >
          <p className="min-w-0 flex-1 py-1 wrap-anywhere">{error}</p>
          <SmallButton
            icon="xmark"
            label="Hide the error"
            onClick={() => setError(null)}
          />
        </div>
      )}
      <div className="pointer-events-none absolute inset-0 rounded-xl shadow-[inset_0_0_0_0.5px_rgb(0_0_0/0.2)] dark:shadow-[inset_0_0_0_1px_rgb(255_255_255/0.16)]" />
    </article>
  );
}

function MainButton(props: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      className="h-6.5 min-w-16 rounded-full bg-white/85 px-3 text-xs font-medium text-black pointed:bg-white active:bg-white/70"
      {...props}
    />
  );
}

function CornerButton({
  className,
  ...props
}: React.ComponentProps<typeof SmallButton>) {
  return (
    <SmallButton
      className={cn(
        "absolute bg-black/45 pointed:bg-white pointed:text-black",
        className,
      )}
      {...props}
    />
  );
}
