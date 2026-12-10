// Blatt-Tabs: welche Tabs offen sind und welcher aktiv ist. Nur Daten und reine Funktionen, ohne
// React und ohne Blattansicht; die Leiste (shell/SheetArea.tsx) und die Fenster (shell/sheetWindows.ts) bauen darauf. Zur
// Laufzeit ohne Importe, damit `node --test` es direkt prüfen kann (desktop/tests/tabs.test.ts).
//
// Der erste Tab zeigt alle Blätter (`page: null`) und bleibt immer. Jeder weitere zeigt ein Blatt. Wie im Browser darf
// ein Blatt in mehreren Tabs offen sein (zwei Ausschnitte): Öffnen legt immer einen neuen Tab an. Springt ein Blatt-Tab
// auf ein anderes Blatt (Verweis, Bild ab), wechselt nur er sein Blatt.
// Ein gelöster Tab (`win`) steht in einem eigenen Fenster: nicht in der Leiste, nie der aktive Tab des Hauptfensters.
// A list tab (`list`) shows a list as a grid; each list is open at most once, and it stays in the bar.

/** Lage eines Fensters in physischen Pixeln (wie die gelösten Reiter). */
export interface WinRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface SheetTab {
  id: string;
  /** Blattnummer; `null` = alle Blätter or a list */
  page: number | null;
  /** the list this tab shows (id of the list definition) */
  list?: string;
  /** in einem eigenen Fenster */
  win?: boolean;
  /** zuletzt gemeldete Lage des eigenen Fensters (bleibt nach dem Andocken für das nächste Lösen) */
  rect?: WinRect;
}

export interface TabsState {
  tabs: SheetTab[];
  active: string;
}

export const ALL_ID = "alle";

export const initialTabs = (): TabsState => ({ tabs: [{ id: ALL_ID, page: null }], active: ALL_ID });

/** Tabs in der Leiste des Hauptfensters (ohne die gelösten). */
export const docked = (s: TabsState) => s.tabs.filter((t) => !t.win);

/** The tab of all sheets: the first one, it always stays. */
export const isAll = (t: SheetTab) => t.page === null && !t.list;

/** Neue Kennung, eindeutig im Zustand; bleibt, wenn der Tab sein Blatt wechselt (die Ansicht des Tabs bleibt dieselbe). */
const nextId = (s: TabsState) => `t${1 + Math.max(0, ...s.tabs.map((t) => Number(t.id.slice(1)) || 0))}`;

/** Nachbar in der Leiste, der aktiv wird, wenn `id` die Leiste verlässt: rechts, sonst links. */
function neighbour(s: TabsState, id: string): string {
  const bar = docked(s);
  const i = bar.findIndex((t) => t.id === id);
  return (bar[i + 1] ?? bar[i - 1] ?? bar[0]).id;
}

/** Blatt in einem neuen Tab öffnen, rechts neben `after` (Vorgabe: der aktive Tab), und aktiv machen. */
export function openTab(s: TabsState, page: number, after: string = s.active): TabsState {
  const at = s.tabs.findIndex((t) => t.id === after);
  const tabs = s.tabs.slice();
  const tab = { id: nextId(s), page };
  tabs.splice(at < 0 ? tabs.length : at + 1, 0, tab);
  return { tabs, active: tab.id };
}

/** Opens a list in a tab next to the active one, or makes its open tab active. */
export function openListTab(s: TabsState, list: string): TabsState {
  const open = s.tabs.find((t) => t.list === list);
  if (open) return activateTab(s, open.id);
  const at = s.tabs.findIndex((t) => t.id === s.active);
  const tabs = s.tabs.slice();
  const tab = { id: nextId(s), page: null, list };
  tabs.splice(at < 0 ? tabs.length : at + 1, 0, tab);
  return { tabs, active: tab.id };
}

/** Zweiter Tab mit demselben Blatt, gleich rechts daneben, aktiv. */
export function duplicateTab(s: TabsState, id: string): TabsState {
  const t = s.tabs.find((q) => q.id === id);
  return t && t.page !== null ? openTab(s, t.page, id) : s;
}

/** Tab schliessen; der Tab «alle Blätter» bleibt. War er aktiv, wird der Nachbar aktiv (rechts, sonst links). */
export function closeTab(s: TabsState, id: string): TabsState {
  const i = s.tabs.findIndex((t) => t.id === id);
  if (i < 0 || isAll(s.tabs[i])) return s;
  const active = s.active === id ? neighbour(s, id) : s.active;
  return { tabs: s.tabs.filter((t) => t.id !== id), active };
}

export function activateTab(s: TabsState, id: string): TabsState {
  return s.tabs.some((t) => t.id === id && !t.win) && s.active !== id ? { ...s, active: id } : s;
}

/** Zum nächsten (`+1`) oder vorigen (`-1`) Tab der Leiste, im Kreis. */
export function stepTab(s: TabsState, delta: number): TabsState {
  const bar = docked(s);
  const n = bar.length;
  const i = bar.findIndex((t) => t.id === s.active);
  return { ...s, active: bar[(((i + delta) % n) + n) % n].id };
}

/** Ein Blatt-Tab zeigt jetzt ein anderes Blatt (die anderen Tabs bleiben, auch mit demselben Blatt). */
export function retargetTab(s: TabsState, id: string, page: number): TabsState {
  const t = s.tabs.find((q) => q.id === id);
  if (!t || t.page === null || t.page === page) return s;
  return { ...s, tabs: s.tabs.map((q) => (q.id === id ? { ...q, page } : q)) };
}

/** Tab in der Leiste verschieben: vor den Tab `before`, `null` = ans Ende. «Alle Blätter» bleibt vorne. */
export function moveTab(s: TabsState, id: string, before: string | null): TabsState {
  const t = s.tabs.find((q) => q.id === id);
  if (!t || isAll(t) || before === id) return s;
  const rest = s.tabs.filter((q) => q.id !== id);
  const at = before === null ? rest.length : rest.findIndex((q) => q.id === before);
  if (at < 1) return s;
  const tabs = [...rest.slice(0, at), t, ...rest.slice(at)];
  return tabs.every((q, i) => q === s.tabs[i]) ? s : { ...s, tabs };
}

/** Tab in ein eigenes Fenster lösen (an `rect`, sonst an der gemerkten Stelle); in der Leiste wird der Nachbar aktiv. */
export function detachTab(s: TabsState, id: string, rect?: WinRect | null): TabsState {
  const t = s.tabs.find((q) => q.id === id);
  if (!t || t.page === null || t.win) return s;
  const active = s.active === id ? neighbour(s, id) : s.active;
  return { tabs: s.tabs.map((q) => (q.id === id ? { ...q, win: true, ...(rect ? { rect } : {}) } : q)), active };
}

/** Gelösten Tab zurück in die Leiste, aktiv. */
export function attachTab(s: TabsState, id: string): TabsState {
  if (!s.tabs.some((q) => q.id === id && q.win)) return s;
  return { tabs: s.tabs.map((q) => (q.id === id ? { id: q.id, page: q.page, ...(q.rect ? { rect: q.rect } : {}) } : q)), active: id };
}

/** Das Fenster eines gelösten Tabs ist verschoben oder in der Grösse geändert. */
export function setTabRect(s: TabsState, id: string, rect: WinRect): TabsState {
  const t = s.tabs.find((q) => q.id === id);
  if (!t?.win) return s;
  const o = t.rect;
  if (o && o.x === rect.x && o.y === rect.y && o.w === rect.w && o.h === rect.h) return s;
  return { ...s, tabs: s.tabs.map((q) => (q.id === id ? { ...q, rect } : q)) };
}

/** Abgleich mit der Blattliste: Tabs von Blättern, die es nicht mehr gibt, gehen zu. */
export function pruneTabs(s: TabsState, pages: number[]): TabsState {
  const have = new Set(pages);
  const tabs = s.tabs.filter((t) => t.page === null || have.has(t.page));
  if (tabs.length === s.tabs.length) return s;
  return { tabs, active: tabs.some((t) => t.id === s.active) ? s.active : ALL_ID };
}

/** Gespeicherte Form je Projekt: die Blatt-Tabs der Reihe nach (Blatt, gelöst, Lage des Fensters) und der aktive als
 *  Stelle in dieser Liste (`null` = alle Blätter). */
export interface SavedTab {
  page: number;
  /** a list tab (then `page` is 0) */
  list?: string;
  win?: boolean;
  rect?: WinRect;
}
export interface SavedTabs {
  tabs: SavedTab[];
  active: number | null;
}

export function saveTabs(s: TabsState): SavedTabs {
  const own = s.tabs.filter((t) => !isAll(t));
  const tabs = own.map((t) => (t.list ? { page: 0, list: t.list } : { page: t.page!, ...(t.win ? { win: true } : {}), ...(t.rect ? { rect: t.rect } : {}) }));
  const at = own.findIndex((t) => t.id === s.active);
  return { tabs, active: at < 0 ? null : at };
}

const isRect = (r: unknown): r is WinRect => !!r && typeof r === "object" && ["x", "y", "w", "h"].every((k) => typeof (r as Record<string, unknown>)[k] === "number");

/** Frühere Form (bis 8.12.2026, ein Blatt je Tab): Blattnummern, aktives Blatt, gelöste Blätter, Lage je Blatt. */
function fromPages(o: { pages: unknown[]; active?: unknown; wins?: unknown; rects?: unknown }): SavedTabs {
  const wins = new Set(Array.isArray(o.wins) ? o.wins : []);
  const rects = (o.rects && typeof o.rects === "object" ? o.rects : {}) as Record<string, unknown>;
  const tabs = o.pages.flatMap((p) => (typeof p === "number" ? [{ page: p, win: wins.has(p), rect: rects[String(p)] as WinRect }] : []));
  const at = tabs.findIndex((t) => t.page === o.active);
  return { tabs, active: at < 0 ? null : at };
}

/** Gespeicherte Tabs wieder aufbauen, nur mit Blättern, die es gibt; Unbrauchbares ergibt den Anfangszustand. */
export function loadTabs(saved: unknown, pages: number[]): TabsState {
  let s = initialTabs();
  const raw = saved as { tabs?: unknown; pages?: unknown; active?: unknown } | null;
  const o: SavedTabs | null = !raw ? null : Array.isArray(raw.pages) ? fromPages(raw as { pages: unknown[] }) : Array.isArray(raw.tabs) ? (raw as SavedTabs) : null;
  if (!o) return s;
  const have = new Set(pages);
  let active = ALL_ID;
  o.tabs.forEach((t, i) => {
    if (t && typeof t.list === "string" && t.list) {
      s = { ...openListTab({ ...s, active: s.tabs[s.tabs.length - 1].id }, t.list), active: ALL_ID };
      if (i === o.active) active = s.tabs[s.tabs.length - 1].id;
      return;
    }
    if (!t || typeof t.page !== "number" || !have.has(t.page)) return;
    s = openTab(s, t.page, s.tabs[s.tabs.length - 1].id);
    const id = s.active;
    if (isRect(t.rect)) s = { ...s, tabs: s.tabs.map((q) => (q.id === id ? { ...q, rect: t.rect } : q)) };
    if (t.win) s = detachTab(s, id);
    else if (i === o.active) active = id;
  });
  return { ...s, active };
}
