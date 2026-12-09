// The tree and the favorites/recent lists of the core, kept current while the explorer is open.

import { useEffect, useState, type Dispatch, type SetStateAction } from "react";
import { useUi } from "../../state";
import { symbolsIpc, type SymLists, type SymTree } from "../ipc";
import { onSymbolsChanged } from "../symbolCache";
import { mem } from "./memory";
import { cachedTree, loadTree } from "./tree";

export function useSymbolData(setOpen: Dispatch<SetStateAction<Set<string>>>) {
  const nav = useUi((s) => s.nav);
  const tool = useUi((s) => s.tool);
  const [tree, setTree] = useState<SymTree | null>(cachedTree());
  const [error, setError] = useState("");
  const [lists, setLists] = useState<SymLists>(mem.lists);

  useEffect(() => {
    let alive = true;
    loadTree()
      .then((t) => {
        if (!alive) return;
        setTree(t);
        // first open: favorites and recent expanded, subject groups collapsed (all visible at a glance)
        if (!mem.open) {
          mem.open = new Set(["fav", "recent"]);
          setOpen(mem.open);
        }
      })
      .catch((e) => alive && setError(String(e)));
    return () => {
      alive = false;
    };
  }, []);

  // libraries changed (symbol editor, AI, PLC symbols): fetch the tree again, keep expanded state and search
  useEffect(() => {
    let alive = true;
    const off = onSymbolsChanged(() => {
      void loadTree()
        .then((t) => alive && setTree(t))
        .catch((e) => alive && setError(String(e)));
    });
    return () => {
      alive = false;
      off();
    };
  }, []);

  // star in the ribbon (variant menu, bar): take over the favorites here
  useEffect(() => {
    const f = (e: Event) => {
      const l = (e as CustomEvent<SymLists>).detail;
      mem.lists = l;
      setLists(l);
    };
    window.addEventListener("kloxy:symlists", f);
    return () => window.removeEventListener("kloxy:symlists", f);
  }, []);

  // recent follows every placed symbol (the project changes, the tool switches)
  useEffect(() => {
    let alive = true;
    void symbolsIpc
      .lists()
      .then((l) => {
        mem.lists = l;
        if (alive) setLists(l);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [nav, tool]);

  return { tree, error, lists, setLists };
}
