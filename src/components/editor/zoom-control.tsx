import { Icon } from "@/components/icon";
import { showMenu } from "@/lib/show-menu";

interface Props {
  /** Of the actual size. */
  percent: number;
  onZoomIn: () => void;
  onZoomOut: () => void;
  onFit: () => void;
  onActualSize: () => void;
}

export function ZoomControl({
  percent,
  onZoomIn,
  onZoomOut,
  onFit,
  onActualSize,
}: Props) {
  const openMenu = () =>
    showMenu([
      { text: "Zoom In", accelerator: "Command+=", action: onZoomIn },
      { text: "Zoom Out", accelerator: "Command+-", action: onZoomOut },
      "separator",
      { text: "Fit in Window", accelerator: "Command+0", action: onFit },
      { text: "Actual Size", accelerator: "Command+1", action: onActualSize },
    ]);

  return (
    <div role="group" aria-label="Zoom" className="flex items-center">
      <Step icon="minus" label="Zoom out (⌘-)" onClick={onZoomOut} />
      <button
        type="button"
        title="Zoom"
        className="h-5 min-w-11 rounded-full px-1 tabular-nums outline-none hover:bg-fill focus-visible:ring-3 focus-visible:ring-ring/50 active:bg-fill-strong"
        onClick={() => void openMenu()}
      >
        {percent}%
      </button>
      <Step icon="plus" label="Zoom in (⌘+)" onClick={onZoomIn} />
    </div>
  );
}

interface StepProps {
  icon: string;
  label: string;
  onClick: () => void;
}

function Step({ icon, label, onClick }: StepProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className="flex size-5 items-center justify-center rounded-full outline-none hover:bg-fill focus-visible:ring-3 focus-visible:ring-ring/50 active:bg-fill-strong"
    >
      <Icon name={icon} size={10} />
    </button>
  );
}
