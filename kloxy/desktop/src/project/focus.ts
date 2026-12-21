// From the project tree to the window of an object: the window opens on that object. `focusObject` names the object,
// a window takes it when it opens (`takeFocus`) or, when it is open already, is told (`onFocus`).

/** The window of each kind of object. */
const PANEL: Record<string, string> = {
  plant: "proj.buildings",
  aggregate: "proj.engineering",
  data_point: "proj.engineering",
  space: "proj.buildings",
  offer: "proj.offers",
  order: "proj.offers",
  document: "proj.documents",
  issue: "proj.documents",
  party: "proj.addressbook",
};

let pending: string | null = null;
const listeners = new Set<(id: string) => void>();

export const kindOf = (id: string): string => id.split(":")[0];
export const panelOf = (id: string): string | null => PANEL[kindOf(id)] ?? null;

/** Names the object the next window of its kind opens on, and tells a window that is open. */
export function focusObject(id: string): void {
  pending = id;
  listeners.forEach((f) => f(id));
}

/** The object waiting for a window of one of `kinds`, once. */
export function takeFocus(kinds: string[]): string | null {
  if (pending && kinds.includes(kindOf(pending))) {
    const id = pending;
    pending = null;
    return id;
  }
  return null;
}

/** Calls `f` for objects named while the window is open; returns what ends it. */
export function onFocus(kinds: string[], f: (id: string) => void): () => void {
  const l = (id: string) => {
    if (kinds.includes(kindOf(id))) {
      pending = null;
      f(id);
    }
  };
  listeners.add(l);
  return () => void listeners.delete(l);
}
