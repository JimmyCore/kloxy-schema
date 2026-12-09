// The symbol tree of the core, fetched once and again after the libraries changed.

import { symbolsIpc, type SymTree } from "../ipc";
import { onSymbolsChanged } from "../symbolCache";

let treeCache: SymTree | null = null;
let treeLoad: Promise<SymTree> | null = null;

// libraries changed: the tree is fetched again on next use
onSymbolsChanged(() => {
  treeCache = null;
  treeLoad = null;
});

/** The tree if it is already loaded. */
export function cachedTree(): SymTree | null {
  return treeCache;
}

export function loadTree(): Promise<SymTree> {
  if (treeCache) return Promise.resolve(treeCache);
  if (!treeLoad) {
    treeLoad = symbolsIpc.tree().then((t) => {
      treeCache = t;
      return t;
    });
    treeLoad.catch(() => (treeLoad = null));
  }
  return treeLoad;
}
