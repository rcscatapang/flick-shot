import { useState } from "react";
import { X } from "lucide-react";

import { Action, CaptureTile } from "@/components/capture/capture-tile";
import { useAutoClose } from "@/components/thumbnails/use-auto-close";
import type { CaptureRecord } from "@/lib/library";

interface Props {
  record: CaptureRecord;
  /** In points. */
  width: number;
  seconds: number | null;
  onClose: () => void;
}

export function CaptureCard({ record, width, seconds, onClose }: Props) {
  const [dragging, setDragging] = useState(false);

  useAutoClose(seconds, dragging, onClose);

  const wanted = (width * record.height) / record.width;
  const height = Math.round(Math.min(Math.max(wanted, 44), width * 0.75));

  return (
    <CaptureTile
      record={record}
      width={width}
      height={height}
      onUsed={onClose}
      onDragging={setDragging}
    >
      <Action label="Close" onClick={onClose}>
        <X />
      </Action>
    </CaptureTile>
  );
}
