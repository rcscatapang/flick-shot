/** What the page stored under a name. Nothing checks the shape of the value. */
export function readSaved<T>(name: string, fallback: T): T {
  try {
    const saved = localStorage.getItem(name);
    return saved ? (JSON.parse(saved) as T) : fallback;
  } catch {
    // The value is damaged, and the next change replaces it.
    return fallback;
  }
}
