// Speicher der Blatt-Tabs (docs/tabs-plan.md): Zustand nach `sheet/tabs.ts`, gemerkt je Projekt im Browserspeicher
// (`sg.tabs`, Schlüssel = Pfad des Schemas). Folgt der Blattliste: ein neues Projekt bringt seine gemerkten Tabs,
// Tabs von entfernten Blättern gehen zu.

import { useSyncExternalStore } from "react";
import { activateTab, closeTab, initialTabs, loadTabs, openTab, pruneTabs, retargetTab, saveTabs, stepTab, type TabsState } from "../sheet/tabs";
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

/** Blatt in einem neuen Tab öffnen (ist es schon offen: dorthin). */
export const openSheetTab = (page: number) => pageNums().includes(page) && set(openTab(state, page));
export const closeSheetTab = (id: string = state.active) => set(closeTab(state, id));
export const activateSheetTab = (id: string) => set(activateTab(state, id));
export const stepSheetTab = (delta: number) => set(stepTab(state, delta));
/** Ein Blatt-Tab ist auf ein anderes Blatt gesprungen. */
export const retargetSheetTab = (id: string, page: number) => set(retargetTab(state, id, page));
