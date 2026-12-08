// Brücke zwischen dem Hauptfenster und den gelösten Fenstern (Tauri-Ereignisse `ui-…`).
//
// Der Kern ist gemeinsam: `invoke` aus jedem Fenster geht an denselben Kern-Thread. Der Speicher der Oberfläche (`store`,
// `checkUi`) und das Dock-Layout gibt es aber je Fenster. Das Hauptfenster ist der Besitzer:
//  - es schickt geänderte Werte an die gelösten Fenster (`ui-state`, nur was sich geändert hat, gebündelt je Bild);
//  - ein gelöstes Fenster schickt seine eigenen Änderungen zurück (`ui-patch`) und übernimmt dann den Stand des Hauptfensters;
//  - was das Blatt braucht (Befehle, Kernbefehle mit Ergebnis, KI-Abgleich, Aufrufe an die Blattansicht, Dock-Aktionen),
//    läuft als Anfrage ans Hauptfenster (`ui-req` → `ui-res`), denn `view.sheet` gibt es nur dort.
// Gelöste Fenster holen den KI-Schnappschuss nie selbst: `ai_snapshot` leert im Kern die Liste geänderter Blätter.
//
// Gezielte Ereignisse (`emitTo`) erreichen in Tauri nur Hörer mit passendem Ziel: jedes Fenster hört auf seinen Namen.

import { emitTo, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { checkUi, type CheckUi } from "../sheet/checkState";
import type { SheetController } from "../sheet";
import { store, view, type UiState } from "../state";
import { isFloat, type DockState } from "./model";
import { dock } from "./store";
import { IS_SHEET_WIN, WINDOW_LABEL } from "./win";

const EV = {
  state: "ui-state",
  patch: "ui-patch",
  req: "ui-req",
  res: "ui-res",
  hello: "ui-hello",
  focus: "ui-focus",
  settings: "ui-settings",
  winfocus: "ui-winfocus",
} as const;

interface StateMsg {
  /** voller Stand (Antwort auf die Anmeldung); Teil-Updates können schon vorher eintreffen */
  full?: boolean;
  ui?: Partial<UiState>;
  check?: Partial<CheckUi>;
  dock?: DockState;
}
interface ReqMsg {
  rid: number;
  from: string;
  kind: string;
  args: unknown[];
}
interface ResMsg {
  rid: number;
  ok: boolean;
  value?: unknown;
  error?: string;
}

/** Werte, die nur das Hauptfenster braucht und sehr oft wechseln (Zeigerstelle, Zoom der Ansicht). */
const NO_SYNC = new Set<string>(["pointer", "zoom"]);

function strip<T extends object>(o: Partial<T>): Partial<T> | undefined {
  let out: Partial<T> | undefined;
  for (const k of Object.keys(o) as (keyof T)[]) {
    if (NO_SYNC.has(k as string)) continue;
    (out ??= {} as Partial<T>)[k] = o[k];
  }
  return out;
}

// ======================================================================== Hauptfenster

const handlers = new Map<string, (...args: unknown[]) => unknown>();

/** Anfrageart, die das Hauptfenster für gelöste Fenster ausführt (`run`, `exec`, `syncAi`, `sheet`, `dock` …). */
export function handle(kind: string, h: (...args: never[]) => unknown) {
  handlers.set(kind, h as (...args: unknown[]) => unknown);
}

const focusedPanels = new Set<string>();
const panelFocusHooks = new Set<(label: string, focused: boolean) => void>();
/** Im Hauptfenster: ein gelöstes Fenster bekommt oder verliert den Fokus. */
export function onPanelFocus(f: (label: string, focused: boolean) => void) {
  panelFocusHooks.add(f);
  return () => panelFocusHooks.delete(f);
}
/** Hat gerade ein gelöstes Fenster den Fokus? (Benachrichtigungen nur, wenn kein Fenster von kloxy.ai vorne ist) */
export const anyPanelFocused = () => focusedPanels.size > 0;

/** Weitere Fenster mit derselben Brücke, die nicht im Dock-Layout stehen (gelöste Blatt-Tabs `blatt-…`). */
const peers = new Set<string>();
export const addPeer = (label: string) => void peers.add(label);
export const removePeer = (label: string) => void peers.delete(label);

const panelLabels = () => [...Object.keys(dock.get().zones).filter(isFloat), ...peers];

let sentUi: Partial<UiState> = {};
let sentCheck: Partial<CheckUi> = {};
let sentDock: DockState | null = null;
let flushTimer: number | undefined;

function diff<T extends object>(cur: T, sent: Partial<T>, skip?: Set<string>): Partial<T> | undefined {
  let out: Partial<T> | undefined;
  for (const k of Object.keys(cur) as (keyof T)[]) {
    if (skip?.has(k as string)) continue;
    if (sent[k] !== cur[k]) {
      (out ??= {} as Partial<T>)[k] = cur[k];
      sent[k] = cur[k];
    }
  }
  return out;
}

function flush() {
  flushTimer = undefined;
  const labels = panelLabels();
  if (!labels.length) return;
  const msg: StateMsg = {};
  const ui = diff(store.get(), sentUi, NO_SYNC);
  const check = diff(checkUi.get(), sentCheck);
  if (ui) msg.ui = ui;
  if (check) msg.check = check;
  if (sentDock !== dock.get()) msg.dock = sentDock = dock.get();
  if (!msg.ui && !msg.check && !msg.dock) return;
  for (const l of labels) void emitTo(l, EV.state, msg).catch(() => undefined);
}

function schedule() {
  if (flushTimer === undefined) flushTimer = window.setTimeout(flush, 16);
}

function fullState(): StateMsg {
  return { full: true, ui: strip(store.get()), check: checkUi.get(), dock: dock.get() };
}

/** Ein Wert in diesem Teilstand öffnet etwas, das nur das Hauptfenster zeigt (Dialog, Fenster, Symbol-Wähler). */
function opensDialog(p: Partial<UiState> | undefined): boolean {
  return !!p && !!(p.dialog || p.panel || p.picker || p.choice || p.form);
}

let mainStarted = false;

/** Im Hauptfenster einmal beim Start: hört auf gelöste Fenster und schickt ihnen den Stand. */
export async function startMainBridge() {
  if (mainStarted) return;
  mainStarted = true;
  store.subscribe(schedule);
  checkUi.subscribe(schedule);
  dock.subscribe(schedule);
  const target = WINDOW_LABEL;
  await listen<StateMsg>(
    EV.patch,
    (e) => {
      const p = e.payload;
      const ui = p.ui ? strip(p.ui) : undefined;
      if (ui) store.set(ui);
      if (p.check) checkUi.set(p.check);
      // ein Dialog aus einem gelösten Fenster erscheint im Hauptfenster: dieses nach vorne
      if (opensDialog(ui)) void getCurrentWindow().setFocus().catch(() => undefined);
    },
    { target },
  );
  await listen<ReqMsg>(
    EV.req,
    async (e) => {
      const { rid, from, kind, args } = e.payload;
      const h = handlers.get(kind);
      let res: ResMsg;
      try {
        if (!h) throw new Error(`Unbekannte Anfrage: ${kind}`);
        const value = await h(...(Array.isArray(args) ? args : []));
        res = { rid, ok: true, value: value === undefined ? null : value };
      } catch (err) {
        res = { rid, ok: false, error: err instanceof Error ? err.message : String(err) };
      }
      void emitTo(from, EV.res, res).catch(() => undefined);
    },
    { target },
  );
  await listen<string>(EV.hello, (e) => void emitTo(e.payload, EV.state, fullState()).catch(() => undefined), { target });
  await listen<{ label: string; focused: boolean }>(
    EV.winfocus,
    (e) => {
      if (e.payload.focused) focusedPanels.add(e.payload.label);
      else focusedPanels.delete(e.payload.label);
      for (const f of panelFocusHooks) f(e.payload.label, e.payload.focused);
    },
    { target },
  );
}

/** Ein gelöstes Fenster ist zu: es hat keinen Fokus mehr. */
export function forgetPanel(label: string) {
  focusedPanels.delete(label);
}

/** Einstellungen haben sich geändert: gelöste Fenster lesen sie neu (Theme hell/dunkel). */
export function broadcastSettings() {
  for (const l of panelLabels()) void emitTo(l, EV.settings, null).catch(() => undefined);
}

/** Ein gelöstes Fenster soll einen Reiter fokussieren (Eingabe der KI, Suchfeld der Symbole). */
export function requestFocus(label: string, tab: string) {
  void emitTo(label, EV.focus, tab).catch(() => undefined);
}

// ======================================================================== gelöstes Fenster

export interface Remote {
  call<T = unknown>(kind: string, ...args: unknown[]): Promise<T>;
}
/** Im gelösten Fenster: Weg zum Hauptfenster. `null` im Hauptfenster. */
export let remote: Remote | null = null;

const pending = new Map<number, { res: (v: unknown) => void; rej: (e: Error) => void; timer: number }>();
let nextRid = 0;

function call<T>(kind: string, ...args: unknown[]): Promise<T> {
  return new Promise<T>((res, rej) => {
    const rid = ++nextRid;
    // Dateidialoge im Hauptfenster dürfen dauern; ohne Antwort nach zwei Minuten gilt das Hauptfenster als weg
    const timer = window.setTimeout(() => {
      pending.delete(rid);
      rej(new Error("Das Hauptfenster antwortet nicht."));
    }, 120_000);
    pending.set(rid, { res: res as (v: unknown) => void, rej, timer });
    const msg: ReqMsg = { rid, from: WINDOW_LABEL, kind, args };
    void emitTo("main", EV.req, msg).catch((e) => {
      window.clearTimeout(timer);
      pending.delete(rid);
      rej(e instanceof Error ? e : new Error(String(e)));
    });
  });
}

const focusHooks = new Set<(tab: string) => void>();
/** Im gelösten Fenster: das Hauptfenster bittet, einen Reiter zu fokussieren. */
export function onFocusRequest(f: (tab: string) => void) {
  focusHooks.add(f);
  return () => focusHooks.delete(f);
}
const settingsHooks = new Set<() => void>();
export function onSettingsBroadcast(f: () => void) {
  settingsHooks.add(f);
  return () => settingsHooks.delete(f);
}

/** Blattansicht im gelösten Fenster: Aufrufe gehen an die Ansicht des Hauptfensters, Werte sind Vorgaben.
 *  Bildschirmstellen (`clickAtClient`) gelten nur im eigenen Fenster und fallen weg. */
function remoteSheet(): SheetController {
  const values: Record<string, unknown> = { zoom: 1, autoLinks: [], look: undefined, lastClient: undefined, pages: [], over: undefined, tool: "select" };
  const dropped = new Set(["clickAtClient", "resize", "cancel", "digit", "finish", "flip"]);
  const proxy = new Proxy(
    {},
    {
      get(_t, p) {
        if (typeof p !== "string" || p === "then" || p === "toJSON") return undefined;
        if (p in values) return values[p];
        // Rückrufe (`onChange`, `onSimClick` …) setzt nur das Hauptfenster
        if (/^on[A-Z]/.test(p)) return undefined;
        if (dropped.has(p)) return () => undefined;
        return (...args: unknown[]) => {
          void call("sheet", p, args).catch(() => undefined);
          return undefined;
        };
      },
      set() {
        return true;
      },
    },
  );
  return proxy as unknown as SheetController;
}

/** Im gelösten Fenster einmal beim Start: Speicher an das Hauptfenster hängen und den Stand holen. */
let panelStart: Promise<void> | null = null;
export function startPanelBridge(): Promise<void> {
  return (panelStart ??= connectPanel());
}

async function connectPanel() {
  trace("Start");
  remote = { call };
  const setUi = store.set;
  store.set = (patch: Partial<UiState>) => {
    const before = store.get();
    setUi(patch);
    // nichts geändert: nichts senden (sonst käme der Wert als neues Objekt zurück und alles zeichnete neu)
    if (store.get() === before) return;
    const p = strip(patch);
    if (p) void emitTo("main", EV.patch, { ui: p } satisfies StateMsg).catch(() => undefined);
  };
  const setCheck = checkUi.set;
  checkUi.set = (patch: Partial<CheckUi>) => {
    setCheck(patch);
    void emitTo("main", EV.patch, { check: patch } satisfies StateMsg).catch(() => undefined);
  };
  // ein gelöster Blatt-Tab hat seine eigene Blattansicht (shell/SheetWindow.tsx)
  if (!IS_SHEET_WIN) view.sheet = remoteSheet();
  const target = WINDOW_LABEL;
  await listen<StateMsg>(
    EV.state,
    (e) => {
      // Stand des Hauptfensters direkt setzen (ohne Rückmeldung an das Hauptfenster)
      const p = e.payload;
      // verbunden erst mit dem vollen Stand: ein Teil-Update vor der Antwort enthält nicht alles (etwa das Layout)
      if (p.full && !hello) {
        trace("voller Stand");
        hello = true;
      }
      if (p.ui) setUi(p.ui);
      if (p.check) setCheck(p.check);
      if (p.dock) dock.set(shareDock(dock.get(), p.dock));
    },
    { target },
  );
  await listen<ResMsg>(
    EV.res,
    (e) => {
      const r = e.payload;
      const w = pending.get(r.rid);
      if (!w) return;
      pending.delete(r.rid);
      window.clearTimeout(w.timer);
      if (r.ok) w.res(r.value);
      else w.rej(new Error(r.error ?? "Fehler im Hauptfenster"));
    },
    { target },
  );
  await listen<string>(EV.focus, (e) => focusHooks.forEach((f) => f(e.payload)), { target });
  await listen(EV.settings, () => settingsHooks.forEach((f) => f()), { target });
  trace("hört");
  // Fokus melden, ohne darauf zu warten: im noch verborgenen Fenster kehrt die Anmeldung dieses Hörers nicht immer zurück
  void getCurrentWindow()
    .onFocusChanged(({ payload }) => void emitTo("main", EV.winfocus, { label: WINDOW_LABEL, focused: payload }).catch(() => undefined))
    .catch(() => undefined);
  // anmelden, bis das Hauptfenster antwortet (anfangs rasch, dann alle zwei Sekunden)
  for (let i = 0; !hello; i++) {
    void emitTo("main", EV.hello, WINDOW_LABEL).then(
      () => trace(`Anmeldung ${i}`),
      (e) => trace(`Anmeldung ${i} Fehler ${String(e)}`),
    );
    await new Promise((r) => window.setTimeout(r, i < 10 ? 150 : 2000));
  }
  trace("verbunden");
}

/** Spur des Verbindens (Prüfstand: `window.__dkTrace`). */
function trace(s: string) {
  const w = window as unknown as { __dkTrace?: string[] };
  (w.__dkTrace ??= []).push(`${Math.round(performance.now())} ${s}`);
}

let hello = false;

/** Gleiche Listen behalten ihre alte Referenz: eine neue Fensterlage (`floats`) zeichnet die Reiter nicht neu. */
function shareDock(old: DockState, next: DockState): DockState {
  const same = (a: string[] | undefined, b: string[]) => !!a && a.length === b.length && a.every((x, i) => x === b[i]);
  const zones: Record<string, string[]> = {};
  for (const [z, l] of Object.entries(next.zones)) zones[z] = same(old.zones[z], l) ? old.zones[z] : l;
  const sameSize = (Object.keys(next.size) as (keyof DockState["size"])[]).every((k) => next.size[k] === old.size[k]);
  const sameActive = Object.keys(next.active).length === Object.keys(old.active).length && Object.entries(next.active).every(([z, t]) => old.active[z] === t);
  return { ...next, zones, size: sameSize ? old.size : next.size, active: sameActive ? old.active : next.active, hidden: same(old.hidden, next.hidden) ? old.hidden : next.hidden };
}
