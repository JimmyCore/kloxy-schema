// Tastatur über dem Blatt: Kürzel → Befehl und die Tasten der Werkzeuge (Esc, Pfeile, Ziffern, Enter, Tab). Gilt im
// Hauptfenster und in einem gelösten Blatt-Tab (dort ohne Befehlszeile; Befehle gehen über die Brücke ans Hauptfenster).

import { nudge } from "../commands/edit";
import { runCommand } from "../commands/registry";
import { store, view } from "../state";

/** Tastenkürzel → Befehl. Buchstaben ohne Strg gehen in die Befehlszeile (AutoCAD). Gelöste Fenster nutzen dieselben Kürzel. */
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

/** Elemente, die ihre Tasten selbst brauchen: der globale Handler lässt Pfeile, Enter, Leertaste und Buchstaben dort in Ruhe. */
const WIDGETS = 'button, select, a[href], summary, [role="button"], [role="tree"], [role="treeitem"], [role="listbox"], [role="option"], [role="menu"], [role="menuitem"], [role="tab"], [role="tablist"]';

export function keyName(e: KeyboardEvent): string {
  const k = e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return (e.altKey && !e.ctrlKey ? "Alt+" : "") + (e.ctrlKey ? "Ctrl+" : "") + (e.shiftKey && (e.key.length > 1 || (e.ctrlKey && /^[a-z]$/i.test(e.key))) ? "Shift+" : "") + k;
}

export interface SheetKeyOptions {
  /** Befehlszeile fokussieren, mit dem ersten Zeichen (nur im Hauptfenster) */
  commandLine?: (key?: string) => void;
  /** Befehl ausführen (Vorgabe: `runCommand`) */
  run?: (id: string) => void;
}

/** Tastendruck im Fenster mit Blatt; nimmt nur, was dem Blatt gehört (Eingabefelder, Dialoge und Bedienelemente behalten ihre Tasten). */
export function sheetKey(e: KeyboardEvent, o: SheetKeyOptions = {}) {
  const run = o.run ?? runCommand;
  // Ereignisse ohne Element als Ziel (Fenster, Dokument) zaehlen wie die Seite selbst
  const t = e.target instanceof Element ? (e.target as HTMLElement) : null;
  if (t?.closest?.("input, textarea, [contenteditable]")) return;
  // Bedienelemente behalten ihre Tasten (Pfeile im Gerätebaum, Enter und Leertaste auf einem Knopf, Auswahllisten);
  // nur Kürzel mit Strg, Alt oder Funktionstaste laufen weiter, sonst ginge Strg+Z nach jedem Klick auf einen Knopf verloren
  const chord = e.ctrlKey || e.altKey || e.metaKey || /^F\d{1,2}$/.test(e.key);
  if (t?.closest?.(WIDGETS)) {
    if (!chord) return;
  } else if (!chord && t && t !== document.body && t !== document.documentElement && !t.closest(".sheet-host")) {
    // sonst nur bei Fokus auf Seite, Blattbereich oder Leinwand
    return;
  }
  // open dialogs and panels keep their keys (Enter, Delete, Ctrl+Z ... must not reach the document behind them)
  if (t?.closest?.('[role="dialog"], [role="menu"]') || store.get().dialog || store.get().panel) return;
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
  // Pfeiltasten verschieben die Auswahl um einen Rasterschritt, mit Umschalt um fünf
  if (e.key.startsWith("Arrow") && !e.ctrlKey && !e.altKey && !e.metaKey && store.get().tool === "select" && store.get().selection > 0) {
    e.preventDefault();
    const n = e.shiftKey ? 5 : 1;
    void nudge(e.key === "ArrowLeft" ? -n : e.key === "ArrowRight" ? n : 0, e.key === "ArrowUp" ? n : e.key === "ArrowDown" ? -n : 0);
    return;
  }
  if (e.key === "Escape") {
    view.sheet?.cancel();
    if (store.get().tool !== "select") run("tool.select");
    store.set({ message: "*Abbruch*" });
    return;
  }
  // Symbol-Werkzeug: R dreht das schwebende Symbol, Umschalt+R spiegelt
  if (store.get().tool === "place" && !e.ctrlKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "r") {
    e.preventDefault();
    run(e.shiftKey ? "tool.place.mirror" : "tool.place.rotate");
    return;
  }
  // Tab: nächste Variante der Familie (Schütz -10 → -11), Umschalt+Tab die vorige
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
  // Autoconnect: Enter zieht die vorgeschlagenen Leitungen
  if (e.key === "Enter" && view.sheet?.autoLinks.length) {
    e.preventDefault();
    run("auto.accept");
    return;
  }
  if (store.get().tool === "line") {
    // Länge tippen: Ziffern, Komma oder Punkt, Rückschritt; Enter zeichnet oder beendet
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
  // Enter oder Leertaste wiederholt den letzten Befehl (AutoCAD)
  if ((e.key === "Enter" || e.key === " ") && store.get().lastCommand) {
    e.preventDefault();
    run(store.get().lastCommand!);
    return;
  }
  // Tippen ohne Strg startet die Befehlszeile (wie AutoCAD)
  if (!e.ctrlKey && !e.altKey && !e.metaKey && e.key.length === 1 && /[\p{L}\d]/u.test(e.key)) {
    e.preventDefault();
    o.commandLine?.(e.key);
  }
}
