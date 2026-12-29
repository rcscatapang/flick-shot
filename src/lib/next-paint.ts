/**
 * Resolves after the page has drawn its current state. A hidden page draws
 * nothing and gets no animation frames, so there it resolves at once.
 */
export function nextPaint(): Promise<void> {
  if (document.visibilityState === "hidden") return Promise.resolve();
  return new Promise((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
  });
}
