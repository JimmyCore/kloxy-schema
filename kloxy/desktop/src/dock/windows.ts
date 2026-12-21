// The main window owns detached panels. The saved layout determines which panels exist.
// User-closed panels return to their dock. Restore bounds only on connected displays.

import { message } from "@tauri-apps/plugin-dialog";
import { confirmExit } from "../commands/confirmExit";
import { core } from "../ipc";
import { drawingQueue } from "../sheet/inputQueue";
import { listen } from "@tauri-apps/api/event";
import { PhysicalPosition, PhysicalSize } from "@tauri-apps/api/dpi";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { availableMonitors, cursorPosition, Effect, getCurrentWindow, monitorFromPoint } from "@tauri-apps/api/window";
import { forgetPanel } from "./bridge";
import { dockFloat, isFloat, rectVisible, setFloatRect, tabLabel, tabMeta, type FloatRect } from "./model";
import { dock, flushDock } from "./store";

interface Entry {
  title: string;
  // Resolves once Tauri creates the window.
  ready: Promise<WebviewWindow | null> | null;
}
// Windows open or being created.
const open = new Map<string, Entry>();
// Closing a panel internally must not dock its tabs again.
const closing = new Set<string>();
let started = false;
let quitting = false;

export const windowTitle = (tabs: string[]) => `kloxy.ai / ${tabs.map(tabLabel).join(", ")}`;

function wanted(): string[] {
  const z = dock.get().zones;
  return Object.keys(z).filter((l) => isFloat(l) && z[l].length > 0);
}

// Restore a visible window position.
export async function placeWindow(w: WebviewWindow, rect: FloatRect | null) {
  const main = getCurrentWindow();
  try {
    const mons = (await availableMonitors()).map((m) => ({ x: m.position.x, y: m.position.y, w: m.size.width, h: m.size.height }));
    if (rect && rectVisible(rect, mons)) {
      // Move before resizing to account for monitor scale changes.
      await w.setPosition(new PhysicalPosition(Math.round(rect.x), Math.round(rect.y)));
      await w.setSize(new PhysicalSize(Math.round(rect.w), Math.round(rect.h)));
      return;
    }
    // Use the main monitor as a fallback.
    const sf = await main.scaleFactor();
    if (rect) await w.setSize(new PhysicalSize(Math.round(Math.min(rect.w, 1400 * sf)), Math.round(Math.min(rect.h, 1000 * sf))));
    const [mp, ms, ws] = await Promise.all([main.outerPosition(), main.outerSize(), w.outerSize()]);
    const x = mp.x + Math.max(0, ms.width - ws.width - Math.round(56 * sf));
    const y = mp.y + Math.round(100 * sf);
    await w.setPosition(new PhysicalPosition(x, y));
  } catch {
    // Keep the platform default when monitor information is unavailable.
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
    // Restore tabs if creating the window failed.
    if (dock.get().zones[label]) dock.set(dockFloat(dock.get(), label));
    return;
  }
  // The layout can change while creation is in progress.
  if (open.get(label) !== entry || !wanted().includes(label)) {
    closing.add(label);
    await w.destroy().catch(() => closing.delete(label));
    return;
  }
  await placeWindow(w, dock.get().floats[label] ?? null);
  await w.show().catch(() => undefined);
  await w.setFocus().catch(() => undefined);
}

// Keep a panel hidden until positioned.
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
    // Owned windows stay above their parent.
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
  // Wait for creation before closing.
  const w = entry?.ready ? await entry.ready : await WebviewWindow.getByLabel(label).catch(() => null);
  if (!w) {
    closing.delete(label);
    return;
  }
  await w.destroy().catch(() => closing.delete(label));
}

// Check whether a panel name is already taken.
export const labelBusy = (label: string) => open.has(label) || closing.has(label);

// Match open panels to the layout.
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

// Restore and focus the panel.
export async function focusWindow(label: string) {
  const w = await WebviewWindow.getByLabel(label).catch(() => null);
  if (!w) return;
  await w.unminimize().catch(() => undefined);
  await w.show().catch(() => undefined);
  await w.setFocus().catch(() => undefined);
}

// Default panel rectangle at the cursor in physical pixels.
export const rectAtCursor = (tab: string) => cursorRect(tabMeta(tab)?.float ?? [400, 640]);

// Convert logical size to physical pixels on the monitor at the cursor.
export async function cursorRect(size: [number, number]): Promise<FloatRect | null> {
  try {
    const p = await cursorPosition();
    // Fallback to the main window scale.
    const mon = await monitorFromPoint(p.x, p.y).catch(() => null);
    const sf = mon?.scaleFactor ?? (await getCurrentWindow().scaleFactor());
    const [w, h] = size;
    return { x: Math.round(p.x - 80 * sf), y: Math.round(p.y - 14 * sf), w: Math.round(w * sf), h: Math.round(h * sf) };
  } catch {
    return null;
  }
}

// Move the panel to the cursor during a tab drag.
export async function moveWindowToCursor(label: string) {
  const w = await WebviewWindow.getByLabel(label).catch(() => null);
  if (!w) return;
  try {
    const [p, sf] = await Promise.all([cursorPosition(), w.scaleFactor()]);
    await w.setPosition(new PhysicalPosition(Math.round(p.x - 80 * sf), Math.round(p.y - 14 * sf)));
  } catch {
    // Preserve the current position.
  }
}

// Register main window listeners once.
export async function startDockWindows() {
  if (started) return;
  started = true;
  dock.subscribe(reconcileWindows);
  // Dock the tabs of a closed panel.
  await listen<string>(
    "panel-closed",
    (e) => {
      const label = e.payload;
      forgetPanel(label);
      // Ignore closures initiated by reconciliation.
      if (closing.delete(label)) return;
      open.delete(label);
      if (!quitting && dock.get().zones[label]) dock.set(dockFloat(dock.get(), label));
    },
    { target: "main" },
  );
  // The panel reports its own bounds.
  await listen<{ label: string; rect: FloatRect }>(
    "ui-geom",
    (e) => dock.set(setFloatRect(dock.get(), e.payload.label, e.payload.rect)),
    { target: "main" },
  );
  // Closing the main window must wait for outstanding edits and the save decision.
  let deciding = false;
  await getCurrentWindow().onCloseRequested(async event => {
    if (deciding || quitting) return event.preventDefault();
    deciding = true;
    try {
      const close = await confirmExit({
        read: () => drawingQueue.run(() => core.workspace()),
        choose: () => message("Änderungen vor dem Schliessen speichern? Mit Nein werden sie verworfen.", {
          title: "Ungespeicherte Änderungen", kind: "warning", buttons: "YesNoCancel",
        }),
        save: async () => (await import("../commands/registry")).execKernel("file.save"),
      });
      if (!close) return event.preventDefault();
      flushDock();
      quitting = true;
    } catch (error) {
      event.preventDefault();
      await message(String(error), { title: "Schema bleibt geöffnet", kind: "error" });
    } finally {
      deciding = false;
    }
  });
  reconcileWindows();
}
