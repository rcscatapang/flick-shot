import React from "react";
import ReactDOM from "react-dom/client";
import { loadPage } from "./load-page";
import "./index.css";

/** Marks the page while another window is in front, for the `behind` styles. */
function followFocus() {
  document.documentElement.toggleAttribute("data-behind", !document.hasFocus());
}
followFocus();
window.addEventListener("focus", followFocus);
window.addEventListener("blur", followFocus);

// React shows a lazy page in `Suspense` only after 300 ms, so the page loads
// before the first render.
const Page = await loadPage();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Page />
  </React.StrictMode>,
);
