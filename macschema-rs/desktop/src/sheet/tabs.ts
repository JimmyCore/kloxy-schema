// Blatt-Tabs (docs/tabs-plan.md): welche Tabs offen sind und welcher aktiv ist. Nur Daten und reine Funktionen, ohne
// React und ohne Blattansicht; die Leiste (SheetTabs.tsx) und die Ansichten bauen darauf. Zur Laufzeit ohne Importe,
// damit `node --test` es direkt prüfen kann (desktop/tests/tabs.test.ts).
//
// Der erste Tab zeigt alle Blätter (`page: null`) und bleibt immer. Jeder weitere zeigt ein Blatt. Ein Blatt ist
// höchstens in einem Tab offen: Öffnen macht einen vorhandenen Tab aktiv. Springt ein Blatt-Tab auf ein anderes
// Blatt (Verweis, Bild ab), wechselt er sein Blatt; ist dieses Blatt schon in einem anderen Tab, geht der andere zu.

export interface SheetTab {
  id: string;
  /** Blattnummer; `null` = alle Blätter */
  page: number | null;
}

export interface TabsState {
  tabs: SheetTab[];
  active: string;
}

export const ALL_ID = "alle";

export const initialTabs = (): TabsState => ({ tabs: [{ id: ALL_ID, page: null }], active: ALL_ID });

/** Neue Kennung, eindeutig im Zustand; bleibt, wenn der Tab sein Blatt wechselt (die Ansicht des Tabs bleibt dieselbe). */
const nextId = (s: TabsState) => `t${1 + Math.max(0, ...s.tabs.map((t) => Number(t.id.slice(1)) || 0))}`;

/** Blatt in einem Tab öffnen (neben dem aktiven) und aktiv machen; ist es schon offen, nur aktiv machen. */
export function openTab(s: TabsState, page: number): TabsState {
  const have = s.tabs.find((t) => t.page === page);
  if (have) return { ...s, active: have.id };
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
  const tabs = s.tabs.filter((t) => t.id !== id);
  const active = s.active === id ? (tabs[i] ?? tabs[i - 1]).id : s.active;
  return { tabs, active };
}

export function activateTab(s: TabsState, id: string): TabsState {
  return s.tabs.some((t) => t.id === id) && s.active !== id ? { ...s, active: id } : s;
}

/** Zum nächsten (`+1`) oder vorigen (`-1`) Tab, im Kreis. */
export function stepTab(s: TabsState, delta: number): TabsState {
  const n = s.tabs.length;
  const i = s.tabs.findIndex((t) => t.id === s.active);
  return { ...s, active: s.tabs[(((i + delta) % n) + n) % n].id };
}

/** Ein Blatt-Tab zeigt jetzt ein anderes Blatt. Hatte ein anderer Tab dieses Blatt, geht er zu. */
export function retargetTab(s: TabsState, id: string, page: number): TabsState {
  const t = s.tabs.find((q) => q.id === id);
  if (!t || t.page === null || t.page === page) return s;
  const tabs = s.tabs.filter((q) => q.page !== page).map((q) => (q.id === id ? { id, page } : q));
  return { tabs, active: tabs.some((q) => q.id === s.active) ? s.active : id };
}

/** Abgleich mit der Blattliste: Tabs von Blättern, die es nicht mehr gibt, gehen zu. */
export function pruneTabs(s: TabsState, pages: number[]): TabsState {
  const have = new Set(pages);
  const tabs = s.tabs.filter((t) => t.page === null || have.has(t.page));
  if (tabs.length === s.tabs.length) return s;
  return { tabs, active: tabs.some((t) => t.id === s.active) ? s.active : ALL_ID };
}

/** Gespeicherte Form je Projekt: Blattnummern der Tabs und das aktive Blatt (`null` = alle). */
export interface SavedTabs {
  pages: number[];
  active: number | null;
}

export function saveTabs(s: TabsState): SavedTabs {
  const pages = s.tabs.flatMap((t) => (t.page === null ? [] : [t.page]));
  return { pages, active: s.tabs.find((t) => t.id === s.active)?.page ?? null };
}

/** Gespeicherte Tabs wieder aufbauen, nur mit Blättern, die es gibt; Unbrauchbares ergibt den Anfangszustand. */
export function loadTabs(saved: unknown, pages: number[]): TabsState {
  let s = initialTabs();
  const o = saved as Partial<SavedTabs> | null;
  if (!o || !Array.isArray(o.pages)) return s;
  const have = new Set(pages);
  for (const p of o.pages) if (typeof p === "number" && have.has(p)) s = openTab(s, p);
  const act = s.tabs.find((t) => t.page === (typeof o.active === "number" ? o.active : null));
  return { ...s, active: act ? act.id : ALL_ID };
}
