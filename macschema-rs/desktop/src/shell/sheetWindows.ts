// Gelöste Blatt-Tabs (docs/tabs-plan.md, T2), Seite des Hauptfensters: je gelöstem Tab ein Fenster `blatt-…` mit
// derselben App und einer eigenen Blattansicht (shell/SheetWindow.tsx). Die Tabs sind die Wahrheit (sheetTabs.ts): ein
// gelöster Tab hat ein Fenster; angedockt, geschlossen oder weggefallen geht es zu. Schliesst der Nutzer das Fenster,
// geht der Tab zu (wie im Browser).
//
// Im Hauptfenster vertritt ein Stellvertreter die Ansicht des Fensters in `view.all`: Aufrufe (neu laden, Auswahl,
// Werkzeug, Vorlage …) gehen als Ereignis `ui-sheet` ans Fenster; die Rückrufe des Fensters kommen als Anfrage `sheetCb`
// zurück und laufen durch dieselbe Verdrahtung wie die Tabs der Leiste (wireSheet). Wurde zuletzt im Fenster geklickt oder
// getippt (oder hat es den Fokus), ist sein Stellvertreter `view.sheet`: Befehle wirken dort (Zoom, Sprünge, Vorlage).

import { emitTo, listen } from "@tauri-apps/api/event";
import type { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { addPeer, handle, onPanelFocus, removePeer } from "../dock/bridge";
import { createWindow, focusWindow, placeWindow } from "../dock/windows";
import type { SheetController } from "../sheet";
import type { WinRect } from "../sheet/tabs";
import { store, view } from "../state";
import { activate, activateDocked, wireSheet } from "./SheetArea";
import { attachSheetTab, closeSheetTab, onTabFocusRequest, setSheetTabRect, SHEET_WIN_SIZE, sheetTabs } from "./sheetTabs";
import { pack } from "./sheetWire";

/** Nachricht ans Fenster: Methode der Ansicht aufrufen oder Feld setzen. */
export type SheetMsg = { call: string; args: unknown[] } | { set: string; value: unknown };

/** Was das Fenster mit jedem Rückruf über seine Ansicht meldet (der Stellvertreter gibt es synchron weiter). */
export interface SheetMirror {
  zoom: number;
  selection: number[];
  page: number;
  tool: string;
}

/** Antwort auf `sheetWin`: welcher Tab, welches Blatt. */
export interface SheetWinInfo {
  tab: string;
  page: number;
}

interface Win {
  label: string;
  tabId: string;
  proxy: SheetController;
  mirror: Record<string, unknown>;
  ready: Promise<WebviewWindow | null>;
}

/** Fenster je Tab-Kennung */
const wins = new Map<string, Win>();
/** Fenster, die wir selbst schliessen: ihr Ende schliesst keinen Tab. */
const closing = new Set<string>();
const proxies = new WeakSet<object>();
let seq = 0;

const byLabel = (label: string) => [...wins.values()].find((w) => w.label === label);

function titleOf(page: number) {
  const p = store.get().pages.find((q) => q.num === page);
  return `kloxy.ai / ${p?.title ? `${page} ${p.title}` : `Blatt ${page}`}`;
}

/** Stellvertreter der Ansicht im Fenster `label`. Werte, die das Hauptfenster synchron liest, spiegelt `mirror`. */
function windowSheet(label: string, page: number): { proxy: SheetController; mirror: Record<string, unknown> } {
  const send = (m: SheetMsg) => void emitTo(label, "ui-sheet", pack(m)).catch(() => undefined);
  const callbacks: Record<string, unknown> = {};
  const mirror: Record<string, unknown> = { only: page, zoom: 1, selection: [], page, tool: store.get().tool, autoLinks: [], autoPage: -1, lastClient: undefined };
  const local: Record<string, (...a: never[]) => unknown> = {
    currentPage: () => mirror.page,
    // Bildschirmstellen und Grösse des Hauptfensters gelten im Fenster nicht
    clickAtClient: () => undefined,
    resize: () => undefined,
    setSelection: (ids: number[], pg: number) => {
      mirror.selection = ids;
      send({ call: "setSelection", args: [ids, pg] });
    },
  };
  const proxy = new Proxy(
    {},
    {
      get(_t, p) {
        if (typeof p !== "string" || p === "then" || p === "toJSON") return undefined;
        if (/^on[A-Z]/.test(p)) return callbacks[p] ?? (() => undefined);
        if (p in local) return local[p];
        if (p in mirror) return mirror[p];
        // Farben und Linien wie die Ansichten des Hauptfensters (dieselben Einstellungen)
        if (p === "look") return view.all.find((c) => !proxies.has(c))?.look;
        return (...args: unknown[]) => {
          send({ call: p, args });
          return undefined;
        };
      },
      set(_t, p, v) {
        if (typeof p !== "string") return true;
        if (/^on[A-Z]/.test(p)) callbacks[p] = v;
        else {
          mirror[p] = v;
          send({ set: p, value: v });
        }
        return true;
      },
    },
  ) as unknown as SheetController;
  proxies.add(proxy);
  return { proxy, mirror };
}

function open(tabId: string, page: number, rect: WinRect | null) {
  const label = `blatt-${++seq}`;
  const { proxy, mirror } = windowSheet(label, page);
  const w: Win = { label, tabId, proxy, mirror, ready: createWindow(label, titleOf(page), SHEET_WIN_SIZE) };
  wins.set(tabId, w);
  addPeer(label);
  view.all.push(proxy);
  wireSheet(proxy, tabId);
  void w.ready.then(async (win) => {
    if (!win) {
      // kein Fenster möglich (Rechte, Betriebssystem): der Tab bleibt in der Leiste
      drop(w);
      attachSheetTab(tabId);
      return;
    }
    // während des Anlegens angedockt oder geschlossen
    if (wins.get(tabId) !== w) {
      closing.add(label);
      await win.destroy().catch(() => closing.delete(label));
      return;
    }
    await placeWindow(win, rect);
    await win.show().catch(() => undefined);
    await win.setFocus().catch(() => undefined);
  });
}

/** Fenster aus der Verwaltung nehmen (die Ansicht des Hauptfensters übernimmt wieder). */
function drop(w: Win) {
  if (wins.get(w.tabId) === w) wins.delete(w.tabId);
  removePeer(w.label);
  view.all = view.all.filter((c) => c !== w.proxy);
  if (view.sheet === w.proxy) activateDocked();
}

async function close(w: Win) {
  drop(w);
  closing.add(w.label);
  const win = await w.ready;
  if (!win) return void closing.delete(w.label);
  await win.destroy().catch(() => closing.delete(w.label));
}

/** Fenster den Tabs angleichen: fehlende öffnen, überzählige schliessen (den Titel führt das Fenster selbst). */
function reconcile() {
  const want = sheetTabs.get().tabs.filter((t) => t.win && t.page !== null);
  for (const t of want) {
    const page = t.page!;
    const w = wins.get(t.id);
    if (!w) {
      open(t.id, page, t.rect ?? null);
      continue;
    }
    // im Fenster auf ein anderes Blatt gesprungen
    if (w.mirror.only !== page) w.mirror.only = w.mirror.page = page;
  }
  for (const w of [...wins.values()]) if (!want.some((t) => t.id === w.tabId)) void close(w);
}

let started = false;

/** Im Hauptfenster einmal, nach der Brücke (dock/host.ts): gemerkte Fenster öffnen und den Tabs folgen. */
export async function startSheetWindows() {
  if (started) return;
  started = true;
  handle("sheetWin", (label: string): SheetWinInfo | null => {
    const w = byLabel(label);
    return w ? { tab: w.tabId, page: w.mirror.only as number } : null;
  });
  handle("sheetCb", (label: string, name: string, args: unknown[], mirror: SheetMirror) => {
    const w = byLabel(label);
    if (!w) return;
    Object.assign(w.mirror, mirror);
    const f = (w.proxy as unknown as Record<string, unknown>)[name];
    if (typeof f === "function") (f as (...a: unknown[]) => unknown)(...(Array.isArray(args) ? args : []));
  });
  // das Fenster wurde bedient: ab jetzt wirken Befehle dort (der Fokus allein genügt nicht: Windows gibt ihn nicht immer)
  handle("sheetActive", (label: string) => {
    const w = byLabel(label);
    if (w && view.sheet !== w.proxy) activate(w.proxy);
  });
  handle("sheetAttach", (label: string) => {
    const w = byLabel(label);
    if (w) attachSheetTab(w.tabId);
  });
  handle("sheetClose", (label: string) => {
    const w = byLabel(label);
    if (w) closeSheetTab(w.tabId);
  });
  // vom Nutzer geschlossen (Rust meldet das Ende jedes Fensters `blatt-…`, nicht beim Beenden des Programms)
  await listen<string>(
    "sheet-closed",
    (e) => {
      if (closing.delete(e.payload)) return;
      const w = byLabel(e.payload);
      if (!w) return;
      drop(w);
      closeSheetTab(w.tabId);
    },
    { target: "main" },
  );
  await listen<{ label: string; rect: WinRect }>(
    "ui-geom",
    (e) => {
      const w = byLabel(e.payload.label);
      if (w) setSheetTabRect(w.tabId, e.payload.rect);
    },
    { target: "main" },
  );
  onPanelFocus((label, focused) => {
    const w = byLabel(label);
    if (w && focused && view.sheet !== w.proxy) activate(w.proxy);
  });
  onTabFocusRequest((id) => {
    const w = wins.get(id);
    if (w) void focusWindow(w.label);
  });
  sheetTabs.subscribe(reconcile);
  reconcile();
}
