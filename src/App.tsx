import { lazy, Suspense } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

const PAGES = {
  main: lazy(() => import("@/pages/main-page")),
  countdown: lazy(() => import("@/pages/countdown-page")),
  editor: lazy(() => import("@/pages/editor-page")),
  pin: lazy(() => import("@/pages/pin-page")),
  scrolling: lazy(() => import("@/pages/scrolling-page")),
  selection: lazy(() => import("@/pages/selection-page")),
  thumbnails: lazy(() => import("@/pages/thumbnails-page")),
};

/** A window's label starts with the name of its page: `selection-1`. */
export default function App() {
  const name = getCurrentWebviewWindow().label.split("-")[0];
  const Page = PAGES[name as keyof typeof PAGES];
  return (
    <Suspense>
      <Page />
    </Suspense>
  );
}
