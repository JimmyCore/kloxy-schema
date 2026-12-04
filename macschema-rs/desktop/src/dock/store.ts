// Speicher des Dock-Layouts. Das Hauptfenster besitzt ihn und merkt ihn im Browserspeicher (`sg.layout`, Feld `dock`);
// gelöste Fenster bekommen eine Kopie über die Brücke (bridge.ts) und schreiben nie selbst.

import { useSyncExternalStore } from "react";
import { normalizeDock, type DockState } from "./model";
import { IS_PANEL } from "./win";

export const LAYOUT_KEY = "sg.layout";

/** Gemeinsames Objekt unter `sg.layout` lesen (Bereiche offen/zu und Dock-Layout). */
export function readLayoutObject(): Record<string, unknown> {
  try {
    const o = JSON.parse(localStorage.getItem(LAYOUT_KEY) ?? "null") as unknown;
    return o && typeof o === "object" ? (o as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

/** Einen Teil von `sg.layout` schreiben, den Rest stehen lassen. Nur das Hauptfenster schreibt. */
export function writeLayoutObject(patch: Record<string, unknown>) {
  if (IS_PANEL) return;
  try {
    localStorage.setItem(LAYOUT_KEY, JSON.stringify({ ...readLayoutObject(), ...patch }));
  } catch {
    // ohne Browserspeicher gilt das Layout bis zum Ende der Sitzung
  }
}

type Listener = () => void;

class DockStore {
  private state: DockState;
  private listeners = new Set<Listener>();
  constructor(s: DockState) {
    this.state = s;
  }
  get = () => this.state;
  set = (next: DockState) => {
    if (next === this.state) return;
    this.state = next;
    for (const l of this.listeners) l();
  };
  subscribe = (l: Listener) => {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  };
}

export const dock = new DockStore(normalizeDock(IS_PANEL ? null : readLayoutObject().dock));

/** Auswahl aus dem Layout. Der Wähler muss einen beständigen Wert liefern (Feld, Zahl, Text), keine neue Liste. */
export function useDock<T>(select: (s: DockState) => T): T {
  return useSyncExternalStore(dock.subscribe, () => select(dock.get()));
}

let timer: number | undefined;
/** Sofort speichern (vor dem Schliessen des Hauptfensters). */
export function flushDock() {
  window.clearTimeout(timer);
  timer = undefined;
  writeLayoutObject({ dock: dock.get() });
}

if (!IS_PANEL) {
  dock.subscribe(() => {
    window.clearTimeout(timer);
    timer = window.setTimeout(flushDock, 150);
  });
}
