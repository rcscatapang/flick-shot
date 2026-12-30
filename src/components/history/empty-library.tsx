import { Icon } from "@/components/icon";
import { useSettings } from "@/hooks/use-settings";
import { formatKeys } from "@/lib/keys";
import { KIND_ICONS, KIND_NAMES, type Kinds } from "@/lib/library";

interface Props {
  kind: Kinds;
  /** The part of the view at the top that the toolbar covers. */
  covered: number;
}

export function EmptyLibrary({ kind, covered }: Props) {
  const keys = useSettings()?.shortcuts.area;
  return (
    <div
      className="absolute inset-0 flex flex-col items-center justify-center pb-30 text-center"
      style={{ top: covered }}
    >
      <Icon
        name={KIND_ICONS[kind]}
        size={40}
        className="text-muted-foreground/60"
      />
      <h2 className="mt-6 text-base font-semibold">
        {kind === "all" ? "No Captures" : `No Captures in ${KIND_NAMES[kind]}`}
      </h2>
      <p className="mt-1 max-w-72 text-muted-foreground">
        {keys
          ? `Press ${formatKeys(keys)} and drag over a part of the screen.`
          : "Choose a capture from the Flick icon in the menu bar."}
      </p>
    </div>
  );
}
