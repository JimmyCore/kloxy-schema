// Handlungen am Dock-Layout, aus jedem Fenster aufrufbar. Im Hauptfenster wirken sie direkt; ein gelöstes Fenster schickt
// sie ans Hauptfenster (`dock`-Anfrage) und zeigt bis zur Antwort schon den neuen Stand (nichts wartet sichtbar).

import { setPanels, store } from "../state";
import { remote, requestFocus } from "./bridge";
import {
  defaultDock,
  dockFloat,
  dockTab,
  FLOAT_PREFIX,
  floatTabs,
  hideTab,
  isDockZone,
  isFloat,
  moveTab,
  setActive,
  setSizes,
  sideOf,
  zoneOfTab,
  type DockSizes,
  type DockState,
  type FloatRect,
} from "./model";
import { dock } from "./store";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { focusWindow, labelBusy, rectAtCursor } from "./windows";

const openKey = { left: "leftOpen", right: "rightOpen", bottom: "bottomOpen" } as const;

/** Bereich eines Reiters im Hauptfenster aufklappen. */
function openSideOf(zone: string) {
  if (!isDockZone(zone)) return;
  const k = openKey[sideOf(zone)];
  if (!store.get()[k]) setPanels({ [k]: true });
}

function forward(op: string, ...args: unknown[]) {
  void remote!.call("dock", op, ...args).catch((e) => store.set({ message: String(e) }));
}

/** Neuer Fenstername für gelöste Reiter (Tauri-Fenstername, Muster `panel-*` in den Rechten). */
function newLabel(s: DockState, first: string): string {
  let label = `${FLOAT_PREFIX}${first}`;
  // auch Namen von Fenstern, die gerade noch schliessen, sind vergeben (sonst träfe deren Abmeldung das neue Fenster)
  for (let n = 2; label in s.zones || label in s.floats || labelBusy(label); n++) label = `${FLOAT_PREFIX}${first}-${n}`;
  return label;
}

/**
 * Reiter zeigen, wo immer er steht: ausgeblendet → an seinen Platz zurück; im Hauptfenster → wählen und den Bereich
 * aufklappen; gelöst → Fenster nach vorne. `focus`: der Reiter soll den Fokus bekommen (Eingabe der KI, Suchfeld).
 * Gibt im Hauptfenster den Bereich zurück, in dem der Reiter jetzt steht.
 */
export function showTab(id: string, opts?: { focus?: boolean }): string | null {
  if (remote) {
    forward("show", id, opts ?? {});
    return null;
  }
  let s = dock.get();
  let z = zoneOfTab(s, id);
  if (!z) {
    s = dockTab(s, id);
    z = zoneOfTab(s, id);
  }
  if (!z) return null;
  dock.set(setActive(s, z, id));
  if (isFloat(z)) {
    void focusWindow(z);
    if (opts?.focus) requestFocus(z, id);
  } else {
    openSideOf(z);
    // kam der Wunsch aus einem gelösten Fenster (Strg+L, Einfg), braucht das Hauptfenster den Fokus des Systems
    if (opts?.focus) void getCurrentWindow().setFocus().catch(() => undefined);
  }
  return z;
}

/** Reiter in einen Bereich setzen (an `index`, sonst ans Ende). */
export function moveTabTo(id: string, zone: string, index?: number) {
  dock.set(moveTab(dock.get(), id, zone, index));
  if (remote) return forward("move", id, zone, index ?? null);
  openSideOf(zone);
}

/** Reiter wählen (Klick auf den Reiter). */
export function activateTab(zone: string, id: string) {
  dock.set(setActive(dock.get(), zone, id));
  if (remote) forward("active", zone, id);
}

/** Reiter als eigenes Fenster lösen; `rect` = Lage in physischen Pixeln (sonst rechts oben aufs Hauptfenster). */
export function detachTabs(ids: string[], rect: FloatRect | null = null) {
  if (remote) return forward("detach", ids, rect);
  if (!ids.length) return;
  const s = dock.get();
  dock.set(floatTabs(s, ids, newLabel(s, ids[0]), rect));
}

/** Lösen an der Mausstelle (Reiter aus dem Fenster gezogen). */
export async function detachAtCursor(id: string) {
  detachTabs([id], await rectAtCursor(id));
}

/** Fenster andocken: alle seine Reiter zurück an ihren Platz. */
export function attachWindow(label: string) {
  if (remote) return forward("attach", label);
  const ids = dock.get().zones[label] ?? [];
  dock.set(dockFloat(dock.get(), label));
  for (const id of ids) {
    const z = zoneOfTab(dock.get(), id);
    if (z) openSideOf(z);
  }
}

/** Einen Reiter aus einem Fenster zurück an seinen Platz. */
export function attachTab(id: string) {
  if (remote) return forward("attachTab", id);
  dock.set(dockTab(dock.get(), id));
  const z = zoneOfTab(dock.get(), id);
  if (z) openSideOf(z);
}

export function hideTabAction(id: string) {
  if (remote) return forward("hide", id);
  dock.set(hideTab(dock.get(), id));
}

export function setDockSizes(patch: Partial<DockSizes>) {
  dock.set(setSizes(dock.get(), patch));
}

/** Grundlayout: alle Reiter an ihren Platz, Fenster zu, Grössen wie am Anfang, alle Bereiche offen. */
export function resetLayout() {
  if (remote) return forward("reset");
  dock.set(defaultDock());
  setPanels({ leftOpen: true, rightOpen: true, bottomOpen: false });
  store.set({ message: "Layout zurückgesetzt: Reiter an ihrem Platz, gelöste Fenster angedockt." });
}

/** KI lösen oder wieder andocken (Befehl im Band „Ansicht“). */
export function toggleChatFloat() {
  if (remote) return forward("toggleChat");
  const z = zoneOfTab(dock.get(), "chat");
  if (z && isFloat(z)) attachTab("chat");
  else detachTabs(["chat"]);
}

/** Im Hauptfenster: Dock-Anfragen der gelösten Fenster ausführen. */
export function runDockOp(op: string, ...a: unknown[]) {
  switch (op) {
    case "show":
      return void showTab(a[0] as string, a[1] as { focus?: boolean });
    case "move":
      return moveTabTo(a[0] as string, a[1] as string, (a[2] as number | null) ?? undefined);
    case "active":
      return activateTab(a[0] as string, a[1] as string);
    case "detach":
      return detachTabs(a[0] as string[], (a[1] as FloatRect | null) ?? null);
    case "attach":
      return attachWindow(a[0] as string);
    case "attachTab":
      return attachTab(a[0] as string);
    case "hide":
      return hideTabAction(a[0] as string);
    case "reset":
      return resetLayout();
    case "toggleChat":
      return toggleChatFloat();
    default:
      throw new Error(`Unbekannte Dock-Aktion: ${op}`);
  }
}
