// Where the settings window opens: a deep link names a setting (and maybe a scope). No React, no DOM.

import type { Target } from "./windowLogic";

let pending: Target | null = null;
const listeners = new Set<() => void>();

/** Leaves the target for the window: it takes it when it opens, or at once when it is open already. */
export function setTarget(t: Target | null) {
  pending = t;
  for (const f of listeners) f();
}

/** The target the window has not used yet; reading it clears it. */
export function takeTarget(): Target | null {
  const t = pending;
  pending = null;
  return t;
}

/** An open window listens for a new deep link. */
export function onTarget(f: () => void): () => void {
  listeners.add(f);
  return () => listeners.delete(f);
}
