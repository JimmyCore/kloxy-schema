// Blatt-Vorlage: bringt die Wahl (sheet/sheetThemeStore.ts) und die Blattfarbe der Einstellungen auf das Blatt.
// Die Oberfläche (Menüband, Fenster) behält ihr Thema; nur das Blatt hat die Vorlagen.

import { effectiveTheme, getSheetPref, setSheetPref, subscribeSheetPref, SHEET_THEMES, themeById } from "../sheet";
import { store, view } from "../state";

/** Die gültige Vorlage auf das Blatt anwenden (nach dem Anlegen der Ansicht, nach Wahl und nach einer anderen Blattfarbe). */
export function applySheetTheme() {
  const c = view.sheet;
  if (!c) return;
  const p = getSheetPref();
  c.setSheetTheme(effectiveTheme(p, store.get().paperDark), { major: p.major, every: p.every, glow: p.glow });
}

// Wahl geändert (Einstellungen, Menüband, anderes Fenster): sofort neu zeichnen
subscribeSheetPref(applySheetTheme);

/** Id der gültigen Vorlage. */
export const currentSheetThemeId = (): string => effectiveTheme(getSheetPref(), store.get().paperDark).id;

/** Vorlage wählen; `null` gibt die Wahl frei: dann bestimmt die Blattfarbe der Einstellungen (hell/dunkel) das Blatt. */
export function chooseSheetTheme(id: string | null) {
  if (id !== null && !themeById(id)) return;
  setSheetPref({ id });
}

/** Zur nächsten Vorlage weiterschalten (Befehl `view.theme`). */
export function cycleSheetTheme() {
  const i = SHEET_THEMES.findIndex((t) => t.id === currentSheetThemeId());
  chooseSheetTheme(SHEET_THEMES[(i + 1) % SHEET_THEMES.length].id);
}
