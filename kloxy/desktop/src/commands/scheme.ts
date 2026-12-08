// Farbschema der Oberfläche (Einstellung `ui.scheme` im Kern): Standard, Feldbus, Dracula.
// Das Schema setzt `data-scheme` am Dokument (Farben in design/tokens.css) und wählt die passende Blatt-Vorlage;
// die Blatt-Vorlage lässt sich danach trotzdem frei ändern.

import { setSheetPref } from "../sheet";
import { store } from "../state";
import { changeSettings, getSettings } from "./settings";

export type SchemeId = "standard" | "feldbus" | "dracula";

export const SCHEMES: { id: SchemeId; name: string; note: string; sheet: string | null }[] = [
  { id: "standard", name: "Standard", note: "Graphit, Akzent Orange, KI grün, Auswahl blau", sheet: null },
  { id: "feldbus", name: "Feldbus", note: "Tannenschwarz, Grün, Lindgrün für die KI, Blau, Schrift Geist", sheet: "feldbus" },
  { id: "dracula", name: "Dracula", note: "Violettgrau mit Pastellfarben, immer dunkel", sheet: "dracula" },
];

export const currentScheme = (): SchemeId => (getSettings()?.ui.scheme as SchemeId) || "standard";

/** Schema wählen: Einstellung speichern, Blatt-Vorlage dazu (Standard: Vorlage folgt wieder der Blattfarbe). */
export async function chooseScheme(id: SchemeId) {
  const s = SCHEMES.find((x) => x.id === id) ?? SCHEMES[0];
  try {
    await changeSettings({ ui: { scheme: s.id } });
  } catch {
    // die Meldung steht schon in der Statusleiste
  }
  setSheetPref({ id: s.sheet });
  store.set({ message: `Farbschema: ${s.name}` });
}

/** Knopf im Menüband: zum nächsten Schema. */
export function cycleScheme() {
  const i = SCHEMES.findIndex((s) => s.id === currentScheme());
  void chooseScheme(SCHEMES[(i + 1) % SCHEMES.length].id);
}
