// State of the explorer that survives switching tabs (the component is unmounted then).

import type { SymLists } from "../ipc";
import { OPEN_KEY } from "./constants";

function readOpen(): Set<string> | null {
  try {
    const raw = localStorage.getItem(OPEN_KEY);
    return raw ? new Set(JSON.parse(raw) as string[]) : null;
  } catch {
    return null;
  }
}

/** Remembers the expanded nodes for the next session. */
export function writeOpen(s: Set<string>) {
  try {
    localStorage.setItem(OPEN_KEY, JSON.stringify([...s]));
  } catch {
    // without browser storage the expanded state lasts for this session only
  }
}

export const mem = {
  lists: { favs: [], recent: [], rev: 0 } as SymLists,
  query: "",
  scroll: 0,
  sel: "",
  /** expanded nodes; `null` until the first open */
  open: readOpen() as Set<string> | null,
};
