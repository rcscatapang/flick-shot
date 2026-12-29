import { ScreenPermission } from "@/components/screen-permission";
import { SettingsView } from "@/components/settings/settings-view";

export default function MainPage() {
  return (
    <main className="h-screen overflow-y-auto bg-background">
      <ScreenPermission />
      <SettingsView />
    </main>
  );
}
