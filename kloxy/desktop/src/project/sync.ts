// Projektsicht aus dem Kern (Navigatorzeilen, Befunde, Feldgeräte). Der Kern zwischenspeichert nach Stand;
// hier wird nur nach einer Änderung kurz gewartet und dann neu geholt.

import { core } from "../ipc";
import { store } from "../state";

/** Wird nach jeder Änderung des Schemas aufgerufen (Färbung, Marken und Prüfergebnisse folgen dem neuen Stand). */
export const changeHooks: (() => void)[] = [];

let timer: number | undefined;
let seq = 0;

/** Nach jeder Änderung des Schemas aufrufen. Mehrere Aufrufe kurz hintereinander holen nur einmal. */
export function refreshProject() {
  window.clearTimeout(timer);
  timer = window.setTimeout(async () => {
    const mine = ++seq;
    try {
      const [nav, problems, io] = await Promise.all([core.navRows(), core.problems(), core.ioRows()]);
      if (mine === seq) {
        store.set({ nav, problems, io });
        for (const h of changeHooks) h();
      }
    } catch {
      // ohne Kern keine Liste
    }
  }, 150);
}

/** Beim Öffnen: auch die Feldgeräte der Bibliotheken holen. */
export async function loadProject() {
  try {
    store.set({ fieldDevices: await core.fieldDevices() });
  } catch {
    store.set({ fieldDevices: [] });
  }
  refreshProject();
}
