// Gelöste Fenster (nur im Hauptfenster): je Fensterbereich des Layouts ein Tauri-Fenster `panel-…` mit derselben App.
// Das Layout ist die Wahrheit: steht ein Fensterbereich mit Reitern darin, gibt es das Fenster; fällt er weg, geht es zu.
// Schliesst der Nutzer ein Fenster, docken seine Reiter an ihrem letzten Platz an (Ereignis `panel-closed` aus Rust).
// Lage und Grösse meldet das Fenster selbst (physische Pixel); beim nächsten Start kommt es dorthin zurück, sofern der
// Bildschirm noch da ist, sonst rechts oben aufs Hauptfenster.

import { listen } from "@tauri-apps/api/event";
import { PhysicalPosition, PhysicalSize } from "@tauri-apps/api/dpi";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { availableMonitors, cursorPosition, Effect, getCurrentWindow, monitorFromPoint } from "@tauri-apps/api/window";
import { forgetPanel } from "./bridge";
import { dockFloat, isFloat, rectVisible, setFloatRect, tabLabel, tabMeta, type FloatRect } from "./model";
import { dock, flushDock } from "./store";

interface Entry {
  title: string;
  /** das Fenster, sobald Tauri es angelegt hat (`null` = ging nicht) */
  ready: Promise<WebviewWindow | null> | null;
}
/** Fenster, die es gibt oder die gerade entstehen. */
const open = new Map<string, Entry>();
/** Fenster, die wir selbst schliessen: ihr `panel-closed` dockt nichts an. */
const closing = new Set<string>();
let started = false;
let quitting = false;

export const windowTitle = (tabs: string[]) => `kloxy.ai / ${tabs.map(tabLabel).join(", ")}`;

function wanted(): string[] {
  const z = dock.get().zones;
  return Object.keys(z).filter((l) => isFloat(l) && z[l].length > 0);
}

/** Fenster an die gemerkte Stelle legen, sofern der Bildschirm noch da ist, sonst rechts oben aufs Hauptfenster. */
export async function placeWindow(w: WebviewWindow, rect: FloatRect | null) {
  const main = getCurrentWindow();
  try {
    const mons = (await availableMonitors()).map((m) => ({ x: m.position.x, y: m.position.y, w: m.size.width, h: m.size.height }));
    if (rect && rectVisible(rect, mons)) {
      // erst auf den Bildschirm, dann die Grösse: wechselt das Fenster dabei den Bildschirm (anderer Skalierungsfaktor),
      // skaliert Windows es um; die Grösse danach gilt dann so, wie sie gemerkt wurde
      await w.setPosition(new PhysicalPosition(Math.round(rect.x), Math.round(rect.y)));
      await w.setSize(new PhysicalSize(Math.round(rect.w), Math.round(rect.h)));
      return;
    }
    // ohne gemerkte Stelle oder auf einem fehlenden Bildschirm: rechts oben im Hauptfenster
    const sf = await main.scaleFactor();
    if (rect) await w.setSize(new PhysicalSize(Math.round(Math.min(rect.w, 1400 * sf)), Math.round(Math.min(rect.h, 1000 * sf))));
    const [mp, ms, ws] = await Promise.all([main.outerPosition(), main.outerSize(), w.outerSize()]);
    const x = mp.x + Math.max(0, ms.width - ws.width - Math.round(56 * sf));
    const y = mp.y + Math.round(100 * sf);
    await w.setPosition(new PhysicalPosition(x, y));
  } catch {
    // ohne Bildschirmangaben bleibt das Fenster, wo Windows es hinlegt
  }
}

async function openWindow(label: string) {
  const s = dock.get();
  const tabs = s.zones[label] ?? [];
  const title = windowTitle(tabs);
  const entry: Entry = { title, ready: null };
  open.set(label, entry);
  entry.ready = createWindow(label, title, tabMeta(tabs[0])?.float ?? [400, 640]);
  const w = await entry.ready;
  if (!w) {
    if (open.get(label) === entry) open.delete(label);
    // kein Fenster möglich (Rechte, Betriebssystem): die Reiter bleiben im Hauptfenster
    if (dock.get().zones[label]) dock.set(dockFloat(dock.get(), label));
    return;
  }
  // während des Anlegens hat das Layout das Fenster schon wieder entfernt (Andocken, Layout zurücksetzen)
  if (open.get(label) !== entry || !wanted().includes(label)) {
    closing.add(label);
    await w.destroy().catch(() => closing.delete(label));
    return;
  }
  await placeWindow(w, dock.get().floats[label] ?? null);
  await w.show().catch(() => undefined);
  await w.setFocus().catch(() => undefined);
}

/** Fenster mit derselben App anlegen (verborgen, bis es liegt), Grösse in logischen Pixeln; `null` = ging nicht. */
export async function createWindow(label: string, title: string, size: [number, number]): Promise<WebviewWindow | null> {
  const main = getCurrentWindow();
  const top = await main.isAlwaysOnTop().catch(() => false);
  const dark = document.documentElement.dataset.theme !== "light";
  const w = new WebviewWindow(label, {
    url: "index.html",
    title,
    width: size[0],
    height: size[1],
    minWidth: 240,
    minHeight: 160,
    visible: false,
    decorations: true,
    resizable: true,
    focus: true,
    // gehört zum Hauptfenster: liegt immer über ihm, auch auf einem anderen Bildschirm frei verschiebbar
    parent: "main",
    alwaysOnTop: top,
    theme: dark ? "dark" : "light",
    transparent: true,
    backgroundColor: [0, 0, 0, 0],
    windowEffects: { effects: [Effect.Acrylic] },
  });
  const ok = await new Promise<boolean>((res) => {
    void w.once("tauri://created", () => res(true));
    void w.once("tauri://error", () => res(false));
  });
  return ok ? w : null;
}

async function closeWindow(label: string) {
  const entry = open.get(label);
  open.delete(label);
  forgetPanel(label);
  closing.add(label);
  // ein Fenster, das gerade entsteht, erst fertig werden lassen (sonst bliebe es verwaist stehen)
  const w = entry?.ready ? await entry.ready : await WebviewWindow.getByLabel(label).catch(() => null);
  if (!w) {
    closing.delete(label);
    return;
  }
  await w.destroy().catch(() => closing.delete(label));
}

/** Ist der Fenstername vergeben (offen, im Entstehen oder im Schliessen)? Neue Fenster bekommen dann einen anderen. */
export const labelBusy = (label: string) => open.has(label) || closing.has(label);

/** Fenster dem Layout angleichen: fehlende öffnen, überzählige schliessen, Titel nachführen. */
export function reconcileWindows() {
  if (!started || quitting) return;
  const want = wanted();
  for (const l of want) {
    const o = open.get(l);
    if (!o) {
      void openWindow(l);
      continue;
    }
    const title = windowTitle(dock.get().zones[l]);
    if (title !== o.title) {
      o.title = title;
      void WebviewWindow.getByLabel(l).then((w) => w?.setTitle(title)).catch(() => undefined);
    }
  }
  for (const l of [...open.keys()]) if (!want.includes(l)) void closeWindow(l);
}

/** Fenster nach vorne holen (auch aus der Taskleiste zurück). */
export async function focusWindow(label: string) {
  const w = await WebviewWindow.getByLabel(label).catch(() => null);
  if (!w) return;
  await w.unminimize().catch(() => undefined);
  await w.show().catch(() => undefined);
  await w.setFocus().catch(() => undefined);
}

/** Rechteck für ein neues Fenster an der Mausstelle (physische Pixel), in der Vorgabegrösse des ersten Reiters. */
export const rectAtCursor = (tab: string) => cursorRect(tabMeta(tab)?.float ?? [400, 640]);

/** Rechteck der Grösse `size` (logische Pixel) an der Mausstelle, in physischen Pixeln. */
export async function cursorRect(size: [number, number]): Promise<FloatRect | null> {
  try {
    const p = await cursorPosition();
    // Skalierung des Bildschirms unter dem Zeiger (zweiter Bildschirm mit anderem Faktor), sonst die des Hauptfensters
    const mon = await monitorFromPoint(p.x, p.y).catch(() => null);
    const sf = mon?.scaleFactor ?? (await getCurrentWindow().scaleFactor());
    const [w, h] = size;
    return { x: Math.round(p.x - 80 * sf), y: Math.round(p.y - 14 * sf), w: Math.round(w * sf), h: Math.round(h * sf) };
  } catch {
    return null;
  }
}

/** Ein bestehendes Fenster an die Mausstelle schieben (Reiter aus dem eigenen Fenster gezogen). */
export async function moveWindowToCursor(label: string) {
  const w = await WebviewWindow.getByLabel(label).catch(() => null);
  if (!w) return;
  try {
    const [p, sf] = await Promise.all([cursorPosition(), w.scaleFactor()]);
    await w.setPosition(new PhysicalPosition(Math.round(p.x - 80 * sf), Math.round(p.y - 14 * sf)));
  } catch {
    // bleibt, wo es ist
  }
}

/** Im Hauptfenster einmal, sobald die Oberfläche steht: gemerkte Fenster öffnen und dem Layout folgen. */
export async function startDockWindows() {
  if (started) return;
  started = true;
  dock.subscribe(reconcileWindows);
  // vom Nutzer geschlossen (Rust meldet das Ende jedes Fensters `panel-…`): Reiter zurück an ihren Platz
  await listen<string>(
    "panel-closed",
    (e) => {
      const label = e.payload;
      forgetPanel(label);
      // selbst geschlossen (Andocken, leer geworden): nichts weiter
      if (closing.delete(label)) return;
      open.delete(label);
      if (!quitting && dock.get().zones[label]) dock.set(dockFloat(dock.get(), label));
    },
    { target: "main" },
  );
  // Lage und Grösse, gemeldet vom Fenster selbst
  await listen<{ label: string; rect: FloatRect }>(
    "ui-geom",
    (e) => dock.set(setFloatRect(dock.get(), e.payload.label, e.payload.rect)),
    { target: "main" },
  );
  // Hauptfenster schliesst: Layout sofort sichern; die gelösten Fenster bleiben als „gelöst“ gemerkt (Rust beendet das Programm)
  await getCurrentWindow()
    .onCloseRequested(() => {
      quitting = true;
      flushDock();
    })
    .catch(() => undefined);
  reconcileWindows();
}

/** Vor dem Schliessen über die eigene Titelleiste: nichts mehr andocken, Layout sichern. */
export function markQuitting() {
  quitting = true;
  flushDock();
}
