import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { message, open } from "@tauri-apps/plugin-dialog";

import { Button } from "@/components/button";
import { Choice, Group, Row, Toggle } from "@/components/settings/fields";
import { ShortcutRow } from "@/components/settings/shortcut-row";
import { useSettings } from "@/hooks/use-settings";
import type { Tool } from "@/lib/selection";
import { TOOL_NAMES, type Settings } from "@/lib/settings";

/** The pages, in the order of the toolbar. */
export const PAGES = {
  general: { name: "General", icon: "gearshape" },
  captures: { name: "Captures", icon: "camera.viewfinder" },
  thumbnails: {
    name: "Thumbnails",
    icon: "rectangle.bottomthird.inset.filled",
  },
  files: { name: "Files", icon: "folder" },
  shortcuts: { name: "Shortcuts", icon: "keyboard" },
};
export type Page = keyof typeof PAGES;

export function SettingsView({ page }: { page: Page }) {
  const settings = useSettings();
  const [error, setError] = useState<string | null>(null);

  if (!settings) return null;

  function change(changes: Partial<Settings>) {
    setError(null);
    invoke("update_settings", { settings: { ...settings, ...changes } }).catch(
      (reason: unknown) => setError(String(reason)),
    );
  }

  async function chooseFolder(current: string) {
    try {
      const folder = await open({ directory: true, defaultPath: current });
      if (folder) change({ folder });
    } catch (reason) {
      setError(String(reason));
    }
  }

  /** What is stored stays unless the person wants it gone. */
  async function changeHistory(keepHistory: boolean) {
    try {
      if (await askAboutStored(keepHistory)) change({ keepHistory });
    } catch (reason) {
      setError(String(reason));
    }
  }

  /** Returns whether to go on. */
  async function askAboutStored(keepHistory: boolean): Promise<boolean> {
    const stored = await invoke<unknown[]>("list_captures");
    if (!keepHistory && stored.length > 0) {
      const captures = stored.length === 1 ? "capture" : "captures";
      const answer = await message("You can't undo this.", {
        title: `Do you also want to delete the ${stored.length} ${captures} in your history?`,
        buttons: { yes: "Delete", no: "Keep", cancel: "Cancel" },
      });
      if (answer !== "Delete" && answer !== "Keep") return false;
      if (answer === "Delete") await invoke("delete_all_captures");
    }
    return true;
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {error && (
        <p
          role="alert"
          className="mx-5 mb-3 rounded-xl bg-destructive/10 px-3 py-2 wrap-anywhere text-destructive select-text"
        >
          {error}
        </p>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="px-5 pt-1">
          {page === "general" && (
            <>
              <Group title="Startup">
                <LaunchAtLogin />
              </Group>
              <Group title="After a capture">
                <Toggle
                  label="Play a sound"
                  checked={settings.playSound}
                  onChange={(playSound) => change({ playSound })}
                />
                <Toggle
                  label="Copy to the clipboard"
                  checked={settings.copyAfterCapture}
                  onChange={(copyAfterCapture) => change({ copyAfterCapture })}
                />
                <Toggle
                  label="Save to the folder"
                  hint="Your edits replace this file, but not a copy that you save yourself."
                  checked={settings.saveAfterCapture}
                  onChange={(saveAfterCapture) => change({ saveAfterCapture })}
                />
                <Toggle
                  label="Show a thumbnail"
                  checked={settings.showThumbnail}
                  onChange={(showThumbnail) => change({ showThumbnail })}
                />
              </Group>
              <Group title="History">
                <Toggle
                  label="Keep a history"
                  hint="Without it, a capture is deleted when you close its thumbnail."
                  checked={settings.keepHistory}
                  onChange={(keepHistory) => void changeHistory(keepHistory)}
                />
                {settings.keepHistory && (
                  <Choice
                    label="Delete captures"
                    value={String(settings.historyDays ?? "never")}
                    options={{
                      "7": "After 7 days",
                      "30": "After 30 days",
                      "90": "After 90 days",
                      "365": "After 1 year",
                      never: "Never",
                    }}
                    onChange={(days) =>
                      change({
                        historyDays: days === "never" ? null : Number(days),
                      })
                    }
                  />
                )}
              </Group>
            </>
          )}
          {page === "captures" && (
            <>
              <Group title="Areas">
                <Toggle
                  label="Always show the crosshair and magnifier"
                  hint="Otherwise, hold Command to show them. Hold Space while you drag to move the area."
                  checked={settings.showGuides}
                  onChange={(showGuides) => change({ showGuides })}
                />
              </Group>
              <Group title="Windows">
                <Toggle
                  label="Add a shadow to windows"
                  hint="Hold Option while you click a window to do the opposite."
                  checked={settings.windowShadow}
                  onChange={(windowShadow) => change({ windowShadow })}
                />
              </Group>
              <Group title="Text">
                <Toggle
                  label="Join the lines of copied text"
                  checked={settings.joinLines}
                  onChange={(joinLines) => change({ joinLines })}
                />
              </Group>
              <Group title="Backgrounds">
                <Choice
                  label="Put captures on a background"
                  hint="Save a preset in the editor first."
                  value={settings.autoBackground}
                  options={{
                    never: "Never",
                    windows: "Windows only",
                    all: "All captures",
                  }}
                  onChange={(autoBackground) => change({ autoBackground })}
                />
                {settings.autoPreset !== null && (
                  <Choice
                    label="Preset"
                    value={settings.autoPreset}
                    options={Object.fromEntries(
                      settings.presets.map(({ name }) => [name, name]),
                    )}
                    onChange={(autoPreset) => change({ autoPreset })}
                  />
                )}
              </Group>
            </>
          )}
          {page === "thumbnails" && (
            <>
              <Group title="Thumbnail">
                <Choice
                  label="Corner"
                  value={settings.thumbnailCorner}
                  options={{
                    bottomLeft: "Bottom left",
                    bottomRight: "Bottom right",
                    topLeft: "Top left",
                    topRight: "Top right",
                  }}
                  onChange={(thumbnailCorner) => change({ thumbnailCorner })}
                />
                <Choice
                  label="Size"
                  value={settings.thumbnailSize}
                  options={{ small: "Small", medium: "Medium", large: "Large" }}
                  onChange={(thumbnailSize) => change({ thumbnailSize })}
                />
                <Choice
                  label="Close by itself"
                  hint="A thumbnail stays while the pointer is on it, or if history does not keep its capture."
                  value={String(settings.thumbnailSeconds ?? "never")}
                  options={{
                    never: "Never",
                    "5": "After 5 seconds",
                    "10": "After 10 seconds",
                    "30": "After 30 seconds",
                    "60": "After 1 minute",
                  }}
                  onChange={(seconds) =>
                    change({
                      thumbnailSeconds:
                        seconds === "never" ? null : Number(seconds),
                    })
                  }
                />
              </Group>
            </>
          )}
          {page === "files" && (
            <>
              <Group title="Saved captures">
                <Row label="Folder" hint={settings.folder}>
                  <Button onClick={() => void chooseFolder(settings.folder)}>
                    Change…
                  </Button>
                </Row>
                <Choice
                  label="Format"
                  value={settings.format}
                  options={{ png: "PNG", jpeg: "JPEG" }}
                  onChange={(format) => change({ format })}
                />
                {settings.format === "jpeg" && (
                  <Choice
                    label="Quality"
                    value={String(settings.quality)}
                    options={{
                      "60": "Low",
                      "80": "Medium",
                      "90": "High",
                      "100": "Best",
                    }}
                    onChange={(quality) => change({ quality: Number(quality) })}
                  />
                )}
                <Toggle
                  label="Scale Retina captures to 1x"
                  hint="Files are smaller and less sharp."
                  checked={settings.scaleTo1x}
                  onChange={(scaleTo1x) => change({ scaleTo1x })}
                />
                <Toggle
                  label="Convert colors to sRGB"
                  hint="Colors look the same on other screens."
                  checked={settings.convertToSrgb}
                  onChange={(convertToSrgb) => change({ convertToSrgb })}
                />
              </Group>
            </>
          )}
          {page === "shortcuts" && (
            <>
              <Group title="Work in every app">
                {Object.entries(TOOL_NAMES).map(([tool, name]) => (
                  <ShortcutRow
                    key={tool}
                    tool={tool as Tool}
                    label={name}
                    keys={settings.shortcuts[tool as Tool] ?? null}
                  />
                ))}
              </Group>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

function LaunchAtLogin() {
  const [enabled, setEnabled] = useState(false);
  const [error, setError] = useState<string | null>(null);

  function show(answer: Promise<boolean>) {
    answer.then(
      (next) => {
        setEnabled(next);
        setError(null);
      },
      (reason: unknown) => setError(String(reason)),
    );
  }
  useEffect(() => show(invoke("get_launch_at_login")), []);

  return (
    <Toggle
      label="Start Flick when you log in"
      error={error}
      checked={enabled}
      onChange={(next) =>
        show(invoke("set_launch_at_login", { enabled: next }))
      }
    />
  );
}
