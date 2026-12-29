import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import { Button } from "@/components/button";
import { Choice, Group, Row, Toggle } from "@/components/settings/fields";
import { ShortcutRow } from "@/components/settings/shortcut-row";
import { useSettings } from "@/hooks/use-settings";
import type { Tool } from "@/lib/selection";
import { TOOL_NAMES, type Settings } from "@/lib/settings";

export function SettingsView() {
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
    const folder = await open({ directory: true, defaultPath: current });
    if (folder) change({ folder });
  }

  return (
    <div className="mx-auto max-w-xl p-6">
      {error && (
        <p role="alert" className="mb-4 text-sm text-destructive">
          {error}
        </p>
      )}
      <Group title="After a capture">
        <Toggle
          label="Copy to the clipboard"
          checked={settings.copyAfterCapture}
          onChange={(copyAfterCapture) => change({ copyAfterCapture })}
        />
        <Toggle
          label="Save to the folder"
          checked={settings.saveAfterCapture}
          onChange={(saveAfterCapture) => change({ saveAfterCapture })}
        />
        <Toggle
          label="Add a shadow to windows"
          hint="Hold Option while you click a window to do the opposite."
          checked={settings.windowShadow}
          onChange={(windowShadow) => change({ windowShadow })}
        />
      </Group>
      <Group title="Files">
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
            options={{ "60": "Low", "80": "Medium", "90": "High", "100": "Best" }}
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
      <Group title="Shortcuts">
        {Object.entries(TOOL_NAMES).map(([tool, name]) => (
          <ShortcutRow
            key={tool}
            tool={tool as Tool}
            label={name}
            keys={settings.shortcuts[tool as Tool] ?? null}
          />
        ))}
      </Group>
      <Group title="General">
        <LaunchAtLogin />
      </Group>
    </div>
  );
}

function LaunchAtLogin() {
  const [enabled, setEnabled] = useState(false);

  useEffect(() => {
    void invoke<boolean>("get_launch_at_login").then(setEnabled);
  }, []);

  return (
    <Toggle
      label="Start Flick when you log in"
      checked={enabled}
      onChange={(next) =>
        void invoke<boolean>("set_launch_at_login", { enabled: next }).then(
          setEnabled,
        )
      }
    />
  );
}
