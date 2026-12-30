import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

const PAGES = {
  about: () => import("@/pages/about-page"),
  main: () => import("@/pages/main-page"),
  countdown: () => import("@/pages/countdown-page"),
  editor: () => import("@/pages/editor-page"),
  pin: () => import("@/pages/pin-page"),
  scrolling: () => import("@/pages/scrolling-page"),
  selection: () => import("@/pages/selection-page"),
  settings: () => import("@/pages/settings-page"),
  thumbnails: () => import("@/pages/thumbnails-page"),
};

/**
 * Loads the page of this window. The label of a window starts with the name of
 * its page: `selection-1`.
 */
export async function loadPage() {
  const name = getCurrentWebviewWindow().label.split("-")[0];
  const page = await PAGES[name as keyof typeof PAGES]();
  return page.default;
}
