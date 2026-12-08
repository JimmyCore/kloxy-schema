// Blatt-Tabs (docs/tabs-plan.md): welche Tabs offen sind und welcher aktiv ist. Nur Daten und reine Funktionen, ohne
// React und ohne Blattansicht; die Leiste (shell/SheetArea.tsx) und die Fenster (shell/sheetWindows.ts) bauen darauf. Zur
// Laufzeit ohne Importe, damit `node --test` es direkt prüfen kann (desktop/tests/tabs.test.ts).
//
// Der erste Tab zeigt alle Blätter (`page: null`) und bleibt immer. Jeder weitere zeigt ein Blatt. Ein Blatt ist
// höchstens in einem Tab offen: Öffnen macht einen vorhandenen Tab aktiv. Springt ein Blatt-Tab auf ein anderes
// Blatt (Verweis, Bild ab), wechselt er sein Blatt; ist dieses Blatt schon in einem anderen Tab, geht der andere zu.
// Ein gelöster Tab (`win`) steht in einem eigenen Fenster: nicht in der Leiste, nie der aktive Tab des Hauptfensters.

/** Lage eines Fensters in physischen Pixeln (wie die gelösten Reiter). */
export interface WinRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface SheetTab {
  id: string;
  /** Blattnummer; `null` = alle Blätter */
  page: number | null;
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

/** Neue Kennung, eindeutig im Zustand; bleibt, wenn der Tab sein Blatt wechselt (die Ansicht des Tabs bleibt dieselbe). */
const nextId = (s: TabsState) => `t${1 + Math.max(0, ...s.tabs.map((t) => Number(t.id.slice(1)) || 0))}`;

/** Nachbar in der Leiste, der aktiv wird, wenn `id` die Leiste verlässt: rechts, sonst links. */
function neighbour(s: TabsState, id: string): string {
  const bar = docked(s);
  const i = bar.findIndex((t) => t.id === id);
  return (bar[i + 1] ?? bar[i - 1] ?? bar[0]).id;
}

/** Blatt in einem Tab öffnen (neben dem aktiven) und aktiv machen; ist es schon offen, nur aktiv machen (ein gelöster
 *  Tab bleibt im Fenster: der Zustand bleibt, das Fenster kommt nach vorne). */
export function openTab(s: TabsState, page: number): TabsState {
  const have = s.tabs.find((t) => t.page === page);
  if (have) return have.win || s.active === have.id ? s : { ...s, active: have.id };
  const at = s.tabs.findIndex((t) => t.id === s.active);
  const tabs = s.tabs.slice();
  const tab = { id: nextId(s), page };
  tabs.splice(at < 0 ? tabs.length : at + 1, 0, tab);
  return { tabs, active: tab.id };
}

/** Tab schliessen; der Tab «alle Blätter» bleibt. War er aktiv, wird der Nachbar aktiv (rechts, sonst links). */
export function closeTab(s: TabsState, id: string): TabsState {
  const i = s.tabs.findIndex((t) => t.id === id);
  if (i < 0 || s.tabs[i].page === null) return s;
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

/** Ein Blatt-Tab zeigt jetzt ein anderes Blatt. Hatte ein anderer Tab dieses Blatt, geht er zu. */
export function retargetTab(s: TabsState, id: string, page: number): TabsState {
  const t = s.tabs.find((q) => q.id === id);
  if (!t || t.page === null || t.page === page) return s;
  const tabs = s.tabs.filter((q) => q.page !== page).map((q) => (q.id === id ? { ...q, page } : q));
  const keep = tabs.some((q) => q.id === s.active);
  return { tabs, active: keep ? s.active : t.win ? ALL_ID : id };
}

/** Tab in der Leiste verschieben: vor den Tab `before`, `null` = ans Ende. «Alle Blätter» bleibt vorne. */
export function moveTab(s: TabsState, id: string, before: string | null): TabsState {
  const t = s.tabs.find((q) => q.id === id);
  if (!t || t.page === null || before === id) return s;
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

/** Gespeicherte Form je Projekt: Blattnummern der Tabs, das aktive Blatt (`null` = alle), gelöste Blätter und die Lage
 *  ihrer Fenster (Schlüssel = Blattnummer). */
export interface SavedTabs {
  pages: number[];
  active: number | null;
  wins?: number[];
  rects?: Record<string, WinRect>;
}

export function saveTabs(s: TabsState): SavedTabs {
  const pages = s.tabs.flatMap((t) => (t.page === null ? [] : [t.page]));
  const out: SavedTabs = { pages, active: s.tabs.find((t) => t.id === s.active)?.page ?? null };
  const wins = s.tabs.flatMap((t) => (t.win && t.page !== null ? [t.page] : []));
  if (wins.length) out.wins = wins;
  const rects = Object.fromEntries(s.tabs.flatMap((t) => (t.rect && t.page !== null ? [[String(t.page), t.rect]] : [])));
  if (Object.keys(rects).length) out.rects = rects;
  return out;
}

const isRect = (r: unknown): r is WinRect => !!r && typeof r === "object" && ["x", "y", "w", "h"].every((k) => typeof (r as Record<string, unknown>)[k] === "number");

/** Gespeicherte Tabs wieder aufbauen, nur mit Blättern, die es gibt; Unbrauchbares ergibt den Anfangszustand. */
export function loadTabs(saved: unknown, pages: number[]): TabsState {
  let s = initialTabs();
  const o = saved as Partial<SavedTabs> | null;
  if (!o || !Array.isArray(o.pages)) return s;
  const have = new Set(pages);
  for (const p of o.pages) if (typeof p === "number" && have.has(p)) s = openTab(s, p);
  const act = s.tabs.find((t) => t.page === (typeof o.active === "number" ? o.active : null));
  s = { ...s, active: act ? act.id : ALL_ID };
  const wins = new Set(Array.isArray(o.wins) ? o.wins : []);
  const rects = o.rects && typeof o.rects === "object" ? o.rects : {};
  for (const t of s.tabs) {
    if (t.page === null) continue;
    const r = rects[String(t.page)];
    if (isRect(r)) s = { ...s, tabs: s.tabs.map((q) => (q.id === t.id ? { ...q, rect: r } : q)) };
    if (wins.has(t.page)) s = detachTab(s, t.id);
  }
  return s;
}
