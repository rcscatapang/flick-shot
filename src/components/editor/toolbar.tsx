import { Fragment } from "react";

import { Icon } from "@/components/icon";
import { ToolbarGroup } from "@/components/toolbar";
import { drawsAndMoves, TOOLS, type EditorTool } from "@/lib/editor/tools";
import { cn } from "@/lib/utils";

function titleOf(tool: EditorTool, label: string, key: string): string {
  const title = `${label} (${key.toUpperCase()})`;
  if (!drawsAndMoves(tool)) return title;
  return `${title}\nHold Option to draw on top of a mark instead of moving it.`;
}

interface Props {
  tool: EditorTool;
  onChange: (tool: EditorTool) => void;
}

export function Toolbar({ tool, onChange }: Props) {
  return (
    <ToolbarGroup label="Tools">
      {TOOLS.map(({ name, label, key, icon, startsGroup }) => (
        <Fragment key={name}>
          {startsGroup && <span className="mx-1 h-4 border-l" />}
          <button
            type="button"
            aria-label={label}
            aria-pressed={tool === name}
            aria-keyshortcuts={key}
            title={titleOf(name, label, key)}
            onClick={() => onChange(name)}
            className={cn(
              "flex h-8 w-7.5 items-center justify-center rounded-full outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
              tool === name
                ? "bg-primary text-primary-foreground behind:bg-fill-strong behind:text-foreground"
                : "hover:bg-fill active:bg-fill-strong",
            )}
          >
            <Icon name={icon} size={14} />
          </button>
        </Fragment>
      ))}
    </ToolbarGroup>
  );
}
