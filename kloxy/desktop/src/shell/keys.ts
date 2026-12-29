import { cycleWorkspace } from "./access";
// Sheet shortcuts in main and detached windows.

import { nudge } from "../commands/edit";
import { lineActivationPending, runCommand } from "../commands/registry";
import { store, view } from "../state";

// Unmodified letters open the command line.
export const KEYS: Record<string, string> = {
  "Ctrl+F1": "view.ribbon",
  "Ctrl+B": "view.left",
  "Ctrl+Shift+B": "view.right",
  "Ctrl+Shift+J": "view.bottom",
  F12: "view.focus",
  "Ctrl+,": "app.settings",
  F1: "app.keys",
  "Ctrl+1": "ws.prinzip",
  "Ctrl+2": "ws.elektro",
  "Ctrl+3": "ws.sps",
  "Ctrl+0": "view.fit",
  "Ctrl+W": "tab.close",
  "Ctrl+Tab": "tab.next",
  "Ctrl+Shift+Tab": "tab.prev",
  "Ctrl++": "view.zoomin",
  "Ctrl+=": "view.zoomin",
  "Ctrl+-": "view.zoomout",
  "Ctrl+S": "file.save",
  "Ctrl+Shift+S": "file.saveas",
  "Ctrl+O": "file.open",
  "Ctrl+N": "file.new",
  "Ctrl+P": "file.print",
  "Ctrl+E": "file.pdf",
  "Ctrl+A": "edit.selectall",
  "Ctrl+Z": "edit.undo",
  "Ctrl+Y": "edit.redo",
  "Ctrl+D": "mod.copy",
  "Ctrl+C": "edit.copy",
  "Ctrl+X": "edit.cut",
  "Ctrl+V": "edit.paste",
  "Ctrl+Shift+V": "edit.paste.orig",
  "Ctrl+F": "edit.find",
  "Ctrl+Shift+P": "check.connections",
  "Ctrl+Shift+F9": "dev.perf",
  F2: "edit.rename",
  "Ctrl+J": "xlink.follow",
  "Alt+ArrowLeft": "nav.back",
  "Alt+ArrowRight": "nav.forward",
  Home: "sheet.first",
  End: "sheet.last",
  "Ctrl+Shift+D": "mod.array",
  "Ctrl+R": "mod.rotate",
  "Ctrl+I": "ai.session",
  "Ctrl+L": "ai.session",
  "Ctrl+Shift+L": "mod.protect",
  "Ctrl+Shift+W": "auto.page",
  PageDown: "sheet.next",
  PageUp: "sheet.prev",
  Insert: "tool.symbol",
  Delete: "mod.delete",
  F7: "view.grid",
  F9: "view.snap",
  F11: "view.track",
};

// Widgets handle navigation, Enter, Space and letters locally.
const WIDGETS = 'button, select, a[href], summary, [role="button"], [role="tree"], [role="treeitem"], [role="listbox"], [role="option"], [role="menu"], [role="menuitem"], [role="tab"], [role="tablist"]';

export function keyName(e: KeyboardEvent): string {
  const k = e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return (e.altKey && !e.ctrlKey ? "Alt+" : "") + (e.ctrlKey ? "Ctrl+" : "") + (e.shiftKey && (e.key.length > 1 || (e.ctrlKey && /^[a-z]$/i.test(e.key))) ? "Shift+" : "") + k;
}

export interface SheetKeyOptions {
  search?: () => void;
  // Focus the command line with an optional initial character.
  commandLine?: (key?: string) => void;
  // Override command dispatch for detached windows.
  run?: (id: string) => void;
}

// Handle shortcuts belonging to the sheet.
export function sheetKey(e: KeyboardEvent, o: SheetKeyOptions = {}) {
  const run = o.run ?? runCommand;
  // Window and document events count as sheet events.
  const t = e.target instanceof Element ? (e.target as HTMLElement) : null;
  if (e.isComposing) return;
  if (o.search && keyName(e) === "Ctrl+K") {
    if (e.defaultPrevented) return;
    const { dialog, panel, picker, signIn } = store.get();
    if (dialog || panel || picker || signIn || t?.closest('[role="dialog"], [role="menu"]')) return;
    e.preventDefault();
    if (!e.repeat) o.search();
    return;
  }
  if (t?.closest?.("input, textarea, [contenteditable]")) return;
  // Allow global shortcuts such as Ctrl+Z even if a button still has focus.
  const chord = e.ctrlKey || e.altKey || e.metaKey || /^F\d{1,2}$/.test(e.key);
  const cancelLine = e.key === "Escape" && !e.defaultPrevented && (store.get().tool === "line" || lineActivationPending()) && t?.closest("button")?.closest(".sg-ribbon");
  if (t?.closest?.(WIDGETS)) {
    if (!chord && !cancelLine) return;
  } else if (!chord && t && t !== document.body && t !== document.documentElement && !t.closest(".sheet-host")) {
    // Require sheet focus for unmodified keys.
    return;
  }
  // open dialogs and panels keep their keys (Enter, Delete, Ctrl+Z ... must not reach the document behind them)
  if (t?.closest?.('[role="dialog"], [role="menu"]') || store.get().dialog || store.get().panel) return;
  if (e.key === "F6" && !e.ctrlKey && !e.altKey && !e.metaKey && !e.defaultPrevented && cycleWorkspace(e.shiftKey)) {
    e.preventDefault();
    return;
  }
  const name = keyName(e);
  if (name === "Ctrl+K") {
    e.preventDefault();
    o.commandLine?.();
    return;
  }
  const id = KEYS[name];
  if (id) {
    e.preventDefault();
    run(id);
    return;
  }
  // Move by one grid step or five with Shift.
  if (e.key.startsWith("Arrow") && !e.ctrlKey && !e.altKey && !e.metaKey && store.get().tool === "select" && store.get().selection > 0) {
    e.preventDefault();
    const n = e.shiftKey ? 5 : 1;
    void nudge(e.key === "ArrowLeft" ? -n : e.key === "ArrowRight" ? n : 0, e.key === "ArrowUp" ? n : e.key === "ArrowDown" ? -n : 0);
    return;
  }
  if (e.key === "Escape") {
    e.preventDefault();
    if (e.repeat) return;
    view.sheet?.cancel("escape");
    store.set({ message: "*Abbruch*" });
    return;
  }
  // Rotate the floating symbol or mirror with Shift.
  if (store.get().tool === "place" && !e.ctrlKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "r") {
    e.preventDefault();
    run(e.shiftKey ? "tool.place.mirror" : "tool.place.rotate");
    return;
  }
  // Cycle through variants.
  if (store.get().tool === "place" && e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.metaKey) {
    e.preventDefault();
    run(e.shiftKey ? "tool.place.variant.back" : "tool.place.variant");
    return;
  }
  if (e.key === "Tab" && store.get().tool === "line") {
    e.preventDefault();
    view.sheet?.flip();
    return;
  }
  // Accept suggested connections.
  if (e.key === "Enter" && view.sheet?.autoLinks.length) {
    e.preventDefault();
    run("auto.accept");
    return;
  }
  if (store.get().tool === "line") {
    // Enter applies a typed length or ends the wire.
    if (/^\d$/.test(e.key) || e.key === "." || e.key === "," || e.key === "Backspace") {
      e.preventDefault();
      view.sheet?.digit(e.key === "Backspace" ? 11 : e.key === "." || e.key === "," ? 10 : parseInt(e.key, 10));
      return;
    }
    if (e.key === "Enter") {
      e.preventDefault();
      view.sheet?.finish();
      return;
    }
  }
  if (store.get().tool === "array" && /^\d$/.test(e.key)) {
    e.preventDefault();
    view.sheet?.digit(parseInt(e.key, 10));
    return;
  }
  if (e.key === "Enter" && (store.get().tool === "shape" || store.get().tool === "array")) {
    e.preventDefault();
    view.sheet?.finish();
    return;
  }
  // Repeat the last command.
  if ((e.key === "Enter" || e.key === " ") && store.get().lastCommand) {
    e.preventDefault();
    run(store.get().lastCommand!);
    return;
  }
  // Start typing in the command line.
  if (!e.ctrlKey && !e.altKey && !e.metaKey && e.key.length === 1 && /[\p{L}\d]/u.test(e.key)) {
    e.preventDefault();
    o.commandLine?.(e.key);
  }
}
