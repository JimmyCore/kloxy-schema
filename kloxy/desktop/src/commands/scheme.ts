// Farbschema der Oberfläche (Einstellung `ui.scheme` im Kern): Standard, Material Light, Feldbus, Dracula.
// Explicit sheet templates and their overrides are independent of the UI palette.

import { store } from "../state";
import { changeSettings, getSettings } from "./settings";

export type SchemeId = import("../settings/ipc").UiSettings["scheme"];

export const SCHEMES: { id: SchemeId; name: string; note: string }[] = [
  { id: "standard", name: "Standard · Graphit", note: "Neutral in Hell oder Dunkel, mit Orange als Akzent" },
  { id: "material", name: "Material Light", note: "Helle Flächen, feine Trennlinien und Petrol als Akzent" },
  { id: "feldbus", name: "Feldbus", note: "Tannenschwarz, Grün, Lindgrün für die KI, Blau, Schrift Geist" },
  { id: "dracula", name: "Dracula", note: "Violettgrau mit Pastellfarben, immer dunkel" },
];

export const currentScheme = (): SchemeId => (getSettings()?.ui.scheme as SchemeId) || "standard";

/** Change the UI palette. Auto paper follows the UI through applySettings. */
export async function chooseScheme(id: SchemeId) {
  const s = SCHEMES.find((x) => x.id === id) ?? SCHEMES[0];
  try {
    await changeSettings({ ui: { scheme: s.id } });
  } catch {
    return;
  }
  store.set({ message: `Farbschema: ${s.name}` });
}

/** Knopf im Menüband: zum nächsten Schema. */
export function cycleScheme() {
  const i = SCHEMES.findIndex((s) => s.id === currentScheme());
  void chooseScheme(SCHEMES[(i + 1) % SCHEMES.length].id);
}
