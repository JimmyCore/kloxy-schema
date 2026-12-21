// Pure logic of the context menu: what an entry does and how the keyboard cursor moves.

import type { MenuItem, Prompt } from "../settings/ipc";

/** Argument `"page,x,y"` of the UI entries. */
export const parts = (arg: string | null) => (arg ?? "").split(",").map((v) => parseFloat(v));

/** What an entry does. */
export type MenuAction =
  | { kind: "prompt"; prompt: Prompt }
  | { kind: "local"; index: number }
  | { kind: "symedit"; id: string; lib: string }
  | { kind: "symsave" }
  | { kind: "tab"; page: number }
  | { kind: "tabwin"; page: number }
  | { kind: "ui"; cmd: string; page: number; x: number; y: number }
  | { kind: "kernel"; cmd: string; arg: string }
  | { kind: "command"; cmd: string };

/** What running an entry means: question first; `ui.…` in the UI; otherwise core command with argument or command of the registry. */
export function menuAction(item: MenuItem): MenuAction {
  if (item.prompt) return { kind: "prompt", prompt: item.prompt };
  if (item.cmd === "ui.local") return { kind: "local", index: Number(item.arg) };
  // Symbol editor: symbol of the device (`id|library`) or the selection as a new symbol
  if (item.cmd === "ui.symedit") {
    const [id, lib] = (item.arg ?? "").split("|");
    return { kind: "symedit", id, lib: lib ?? "" };
  }
  if (item.cmd === "ui.symsave") return { kind: "symsave" };
  if (item.cmd === "ui.tab") return { kind: "tab", page: Number(item.arg) };
  if (item.cmd === "ui.tabwin") return { kind: "tabwin", page: Number(item.arg) };
  if (item.cmd.startsWith("ui.")) {
    const [page, x, y] = parts(item.arg);
    return { kind: "ui", cmd: item.cmd, page, x, y };
  }
  if (item.arg !== null) return { kind: "kernel", cmd: item.cmd, arg: item.arg };
  return { kind: "command", cmd: item.cmd };
}

/** Indexes of the entries the cursor can stop at. */
export const usableIndexes = (items: MenuItem[]) => items.map((it, i) => ((it.kind === "item" || it.kind === "sub") && it.enabled ? i : -1)).filter((i) => i >= 0);

/** Indexes of the entries of a submenu the cursor can stop at. */
export const usableSubIndexes = (items: MenuItem[]) => items.map((c, i) => (c.kind === "item" && c.enabled ? i : -1)).filter((i) => i >= 0);

/** The next entry in `list` after `cur` in direction `d` (1 or -1), wrapping around; without a current one the first or last. */
export function stepCursor(list: number[], cur: number, d: number): number {
  const at = list.indexOf(cur);
  return list[at < 0 ? (d > 0 ? 0 : list.length - 1) : (at + d + list.length) % list.length];
}

/** Keep one flyout per command. Deeper groups (e.g. PLC cards) are headings, never actions.
 * Preserve the core's full arguments and the disabled state of every ancestor. */
export function menuRows(items: MenuItem[]): MenuItem[] {
  function rows(children: MenuItem[], enabled: boolean): MenuItem[] {
    const result: MenuItem[] = [];
    for (const child of children) {
      if (child.kind === "sub") {
        result.push({ ...child, kind: "note", enabled: false, items: [] });
        result.push(...rows(child.items, enabled && child.enabled));
      } else {
        result.push(enabled ? child : { ...child, enabled: false });
      }
    }
    return result;
  }
  return items.map(item => item.kind === "sub" ? { ...item, items: rows(item.items, item.enabled) } : item);
}
