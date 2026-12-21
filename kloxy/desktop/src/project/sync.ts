// Debounce revision-based project queries after edits.

import { core } from "../ipc";
import { store } from "../state";

// Notify subscribers after publishing the current project snapshot.
export const changeHooks: (() => void)[] = [];

let timer: number | undefined;
let seq = 0;

// Invalidate any pending result immediately, including during the debounce interval.
export function refreshProject() {
  window.clearTimeout(timer);
  const mine = ++seq;
  timer = window.setTimeout(async () => {
    try {
      const [nav, problems, io] = await Promise.all([core.navRows(), core.problems(), core.ioRows()]);
      if (mine === seq) {
        store.set({ nav, problems, io });
        for (const h of changeHooks) h();
      }
    } catch {
      // Keep the previous snapshot if the core is unavailable.
    }
  }, 150);
}

// Load library devices when opening a project.
export async function loadProject() {
  try {
    store.set({ fieldDevices: await core.fieldDevices() });
  } catch {
    store.set({ fieldDevices: [] });
  }
  refreshProject();
}
