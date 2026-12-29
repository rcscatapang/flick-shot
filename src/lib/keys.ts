/** Where each arrow key points. */
export const ARROWS: Record<string, [right: number, down: number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

const MODIFIERS = [
  ["Control", "⌃"],
  ["Alt", "⌥"],
  ["Shift", "⇧"],
  ["Super", "⌘"],
] as const;

const NAMES: Record<string, string> = {
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
  Backquote: "`",
  Backslash: "\\",
  BracketLeft: "[",
  BracketRight: "]",
  Comma: ",",
  Equal: "=",
  Minus: "-",
  Period: ".",
  Quote: "'",
  Semicolon: ";",
  Slash: "/",
};

type Pressed = Pick<
  KeyboardEvent,
  "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey"
>;

/** The keys as Rust stores them, such as `Control+Shift+Digit4`. `null` while only modifiers are down. */
export function keysOf(event: Pressed): string | null {
  if (
    /^(Control|Alt|Shift|Meta)(Left|Right)$|^CapsLock$|^Fn$/.test(event.code)
  ) {
    return null;
  }
  const down = {
    Control: event.ctrlKey,
    Alt: event.altKey,
    Shift: event.shiftKey,
    Super: event.metaKey,
  };
  const modifiers = MODIFIERS.map(([name]) => name).filter(
    (name) => down[name],
  );
  return [...modifiers, event.code].join("+");
}

/** The keys as macOS menus show them, such as `⌃⇧4`. */
export function formatKeys(keys: string): string {
  const symbols: Record<string, string> = Object.fromEntries(MODIFIERS);
  return keys
    .split("+")
    .map((key) => symbols[key] ?? NAMES[key] ?? key.replace(/^(Key|Digit)/, ""))
    .join("");
}
