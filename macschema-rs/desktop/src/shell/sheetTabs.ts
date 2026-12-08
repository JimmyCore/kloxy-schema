// Speicher der Blatt-Tabs (docs/tabs-plan.md): Zustand nach `sheet/tabs.ts`, gemerkt je Projekt im Browserspeicher
// (`sg.tabs`, Schlüssel = Pfad des Schemas). Folgt der Blattliste: ein neues Projekt bringt seine gemerkten Tabs,
// Tabs von entfernten Blättern gehen zu.

import { useSyncExternalStore } from "react";
import { activateTab, attachTab, closeTab, detachTab, initialTabs, loadTabs, moveTab, openTab, pruneTabs, retargetTab, saveTabs, setTabRect, stepTab, type TabsState, type WinRect } from "../sheet/tabs";
import { cursorRect } from "../dock/windows";
import { store } from "../state";

const KEY = "sg.tabs";

let state: TabsState = initialTabs();
let path = "";
const listeners = new Set<() => void>();

function readAll(): Record<string, unknown> {
  try {
    const o = JSON.parse(localStorage.getItem(KEY) ?? "null") as unknown;
    return o && typeof o === "object" ? (o as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

function persist() {
  if (!path) return;
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...readAll(), [path]: saveTabs(state) }));
  } catch {
    // ohne Browserspeicher gelten die Tabs bis zum Ende der Sitzung
  }
}

function set(next: TabsState) {
  if (next === state) return;
  state = next;
  persist();
  for (const l of listeners) l();
}

const pageNums = () => store.get().pages.map((p) => p.num);

/** Dem Projekt und seiner Blattliste folgen (einmal beim Start anmelden). */
export function startSheetTabs() {
  let pages = store.get().pages;
  store.subscribe(() => {
    const s = store.get();
    if (s.docPath !== path) {
      path = s.docPath;
      pages = s.pages;
      state = loadTabs(path ? readAll()[path] : null, pageNums());
      for (const l of listeners) l();
    } else if (s.pages !== pages) {
      pages = s.pages;
      set(pruneTabs(state, pageNums()));
    }
  });
}

export const sheetTabs = {
  get: () => state,
  subscribe(l: () => void) {
    listeners.add(l);
    return () => void listeners.delete(l);
  },
};

export const useSheetTabs = () => useSyncExternalStore(sheetTabs.subscribe, sheetTabs.get);

const focusHooks = new Set<(id: string) => void>();
/** Das Fenster eines gelösten Tabs soll nach vorne (shell/sheetWindows.ts). */
export function onTabFocusRequest(f: (id: string) => void) {
  focusHooks.add(f);
  return () => focusHooks.delete(f);
}
const tabOf = (page: number) => state.tabs.find((t) => t.page === page);

/** Blatt in einem neuen Tab öffnen (ist es schon offen: dorthin, auch in sein Fenster). */
export function openSheetTab(page: number) {
  if (!pageNums().includes(page)) return;
  const have = tabOf(page);
  if (have?.win) for (const f of focusHooks) f(have.id);
  else set(openTab(state, page));
}

/** Blatt in einem eigenen Fenster öffnen (an `rect`); der aktive Tab der Leiste bleibt. */
export function openSheetWindow(page: number, rect?: WinRect | null) {
  if (!pageNums().includes(page)) return;
  const have = tabOf(page);
  if (have?.win) return void focusHooks.forEach((f) => f(have.id));
  const before = state.active;
  const opened = have ? state : openTab(state, page);
  const s = detachTab(opened, opened.tabs.find((t) => t.page === page)!.id, rect);
  set(s.tabs.some((t) => t.id === before && !t.win) ? { ...s, active: before } : s);
}
export const closeSheetTab = (id: string = state.active) => set(closeTab(state, id));
export const activateSheetTab = (id: string) => set(activateTab(state, id));
export const stepSheetTab = (delta: number) => set(stepTab(state, delta));
/** Tab in der Leiste vor `before` verschieben (`null` = ans Ende). */
export const moveSheetTab = (id: string, before: string | null) => set(moveTab(state, id, before));
/** Tab in ein eigenes Fenster lösen (Vorgabe: der aktive). */
export const detachSheetTab = (id: string = state.active, rect?: WinRect | null) => set(detachTab(state, id, rect));
export const attachSheetTab = (id: string) => set(attachTab(state, id));
export const setSheetTabRect = (id: string, rect: WinRect) => set(setTabRect(state, id, rect));
/** Vorgabegrösse eines gelösten Blatt-Tabs (logische Pixel). */
export const SHEET_WIN_SIZE: [number, number] = [1100, 800];
/** Tab lösen, das Fenster an die Maus (sonst an seine gemerkte Stelle). */
export const detachAtCursor = async (id: string = state.active) => detachSheetTab(id, (await cursorRect(SHEET_WIN_SIZE)) ?? undefined);
/** Blatt in einem eigenen Fenster an der Maus öffnen. */
export const openWindowAtCursor = async (page: number) => openSheetWindow(page, await cursorRect(SHEET_WIN_SIZE));
/** Ein Blatt-Tab ist auf ein anderes Blatt gesprungen. */
export const retargetSheetTab = (id: string, page: number) => set(retargetTab(state, id, page));
