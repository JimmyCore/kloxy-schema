// Symbol names (for labels and messages) and the favourites of the part bar, saved in the core like in the symbol
// explorer.

import { store } from "../state";
import { symbolsIpc } from "./ipc";
import { setRoleIds } from "./partSets";
import { emit } from "./partsRev";
import { onSymbolsChanged } from "./symbolCache";

/** Name and sheet kind of a symbol (from the library tree). Keys in upper case. */
const syms = new Map<string, { id: string; name: string; principle: boolean }>();
let namesLoad: Promise<void> | null = null;
export function symbolName(id: string): string {
  return syms.get(id.toUpperCase())?.name ?? id;
}
export function loadSymbolNames(): Promise<void> {
  if (!namesLoad) {
    const roles = symbolsIpc
      .roles()
      .then((rows) => {
        setRoleIds(Object.fromEntries(rows.filter((r) => r.current).map((r) => [r.key, r.current!.id])));
      })
      .catch(() => undefined);
    namesLoad = Promise.all([symbolsIpc.tree(), roles])
      .then(([t]) => {
        syms.clear();
        for (const l of t.libs)
          for (const s of l.sectors)
            for (const g of s.groups)
              for (const y of g.syms) {
                const k = y.id.toUpperCase();
                if (!syms.has(k)) syms.set(k, { id: y.id, name: y.name, principle: y.principle });
              }
        emit();
      })
      .catch(() => {
        namesLoad = null;
      });
  }
  return namesLoad;
}

/** The favourites now (symbol ids). */
export function favoriteIds(): string[] {
  return favs;
}

/** Name, id and sheet kind of a symbol from the library tree (any case of the id), if the tree knows it. */
export function symInfo(id: string): { id: string; name: string; principle: boolean } | undefined {
  return syms.get(id.toUpperCase());
}

// Libraries or company standard changed: fetch names and roles again
onSymbolsChanged(() => {
  namesLoad = null;
  void loadSymbolNames();
});

let favs: string[] = [];
let favsLoaded = false;

/** Fetch the favourites again (at start and when the window gets focus: a detached explorer changes them in the other window). */
export function loadFavs(): Promise<void> {
  return symbolsIpc
    .lists()
    .then((l) => setFavs(l.favs))
    .catch(() => undefined);
}

/** Take over a new favourites list; also tells the symbol explorer in the same window. */
export function setFavs(next: string[]) {
  favsLoaded = true;
  if (next.length === favs.length && next.every((f, i) => f === favs[i])) return;
  favs = next;
  emit();
}

export function isFav(id: string): boolean {
  return favs.some((f) => f.toUpperCase() === id.toUpperCase());
}

export async function setFav(id: string, on: boolean): Promise<void> {
  try {
    const l = await symbolsIpc.fav(id, on);
    setFavs(l.favs);
    window.dispatchEvent(new CustomEvent("kloxy:symlists", { detail: l }));
    store.set({ message: on ? `In der Leiste: ${symbolName(id)}` : `Aus der Leiste: ${symbolName(id)}` });
  } catch (e) {
    store.set({ message: String(e) });
  }
}

export const favsReady = () => favsLoaded && syms.size > 0;
