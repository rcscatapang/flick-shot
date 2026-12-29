import { Menu, type MenuItemOptions } from "@tauri-apps/api/menu";

export type Entry = MenuItemOptions | "separator";

let last: Menu | null = null;

/** Opens a menu of macOS at the pointer. */
export async function showMenu(entries: Entry[]) {
  // The last menu stays until now, because its action can run after it closes.
  await last?.close();
  last = await Menu.new({
    items: entries.map((entry) =>
      entry === "separator" ? { item: "Separator" } : entry,
    ),
  });
  await last.popup();
}
