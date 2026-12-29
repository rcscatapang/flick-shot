import { cn } from "@/lib/utils";
import { TOOLS, type EditorTool } from "@/lib/editor/tools";

interface Props {
  tool: EditorTool;
  onChange: (tool: EditorTool) => void;
}

export function Toolbar({ tool, onChange }: Props) {
  return (
    <div role="toolbar" aria-label="Tools" className="flex gap-0.5">
      {TOOLS.map(({ name, label, key, icon: Icon }) => (
        <button
          key={name}
          type="button"
          aria-label={label}
          aria-pressed={tool === name}
          aria-keyshortcuts={key}
          title={`${label} (${key.toUpperCase()})`}
          onClick={() => onChange(name)}
          className={cn(
            "flex size-8 items-center justify-center rounded-md text-muted-foreground outline-none hover:bg-accent hover:text-accent-foreground focus-visible:ring-2 focus-visible:ring-ring [&_svg]:size-4",
            tool === name &&
              "bg-primary text-primary-foreground hover:bg-primary hover:text-primary-foreground",
          )}
        >
          <Icon fill={name === "filled" ? "currentColor" : "none"} />
        </button>
      ))}
    </div>
  );
}
