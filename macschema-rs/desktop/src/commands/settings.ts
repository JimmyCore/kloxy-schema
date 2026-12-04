// Einstellungen in der Oberfläche: eine Kopie des Stands aus dem Kern (Datei `einstellungen.json`), die Wirkungen auf
// Theme, Blattfarbe, Rasterform, Scrollen und Pfadeinteilung, und das Ändern über den Kern. Der Kern ist der einzige
// Speicherort: was früher im Browserspeicher lag (Firmenordner, Rollen), steht jetzt in den Einstellungen.

import { settingsIpc, type Settings, type SettingsPatch } from "../ipc_settings";
import { store, view } from "../state";
import { effectiveTheme, getSheetPref, setSheetPref } from "../sheet";
import { applySheetTheme } from "./sheetTheme";

let current: Settings | null = null;
const listeners = new Set<() => void>();

/** Der zuletzt geholte Stand (`null`, solange der Kern nicht geantwortet hat). */
export const getSettings = (): Settings | null => current;

/** Auf Änderungen hören (Einstellungsfenster); liefert die Abmeldung. */
export function onSettings(f: () => void): () => void {
  listeners.add(f);
  return () => listeners.delete(f);
}

const systemDark = () => {
  try {
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  } catch {
    return true;
  }
};

/** Oberfläche dunkel? Aus dem Themamodus (0 System, 1 hell, 2 dunkel). */
const uiDark = (s: Settings) => s.ui.theme_mode === 2 || (s.ui.theme_mode === 0 && systemDark());

/** Die Wirkungen auf die Blattansicht (nach dem Anlegen der Ansicht und nach jeder Änderung). */
export function applyToSheet(s: Settings | null = current) {
  const c = view.sheet;
  if (!c || !s) return;
  c.setLook({ gridStyle: s.sheet.grid_style, crosshair: s.sheet.crosshair, localGrid: s.sheet.local_grid, gridStep: s.sheet.grid, paths: s.sheet.show_paths, pageScroll: s.ui.scroll === "seite", pins: s.sheet.pins_always });
}

/** Theme, Blattfarbe und Blattansicht nach dem Stand der Einstellungen. */
function applySettings(s: Settings) {
  current = s;
  const scheme = s.ui.scheme || "standard";
  const dark = scheme === "dracula" || uiDark(s);
  document.documentElement.dataset.scheme = scheme;
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  const paperDark = s.ui.paper === 1 || (s.ui.paper === 2 && dark);
  store.set({ paperDark });
  // die Vorlage des Blatts folgt der Blattfarbe, solange keine Vorlage gewählt ist (gleiche Vorlage: nichts neu zeichnen)
  applySheetTheme();
  applyToSheet(s);
  for (const f of listeners) f();
}

/** Früher lagen der Firmenordner und die Rolle „pflegt den Firmenstandard“ im Browserspeicher: einmal in die Datei übernehmen. */
async function migrateBrowserStorage() {
  try {
    const dir = localStorage.getItem("sg.companyDir");
    const manager = localStorage.getItem("sg.standardManager");
    if (dir === null && manager === null) return;
    const s = current;
    const patch: SettingsPatch = { paths: {} };
    if (dir && s && !s.paths.company_dir) patch.paths!.company_dir = dir;
    if (manager === "1" && s && !s.paths.standard_manager) patch.paths!.standard_manager = true;
    if (Object.keys(patch.paths!).length) await changeSettings(patch);
    localStorage.removeItem("sg.companyDir");
    localStorage.removeItem("sg.standardManager");
  } catch {
    // ohne Browserspeicher gibt es nichts zu übernehmen
  }
}

let watching = false;

/** Beim Start: Stand aus dem Kern holen und anwenden. Ohne Antwort bleiben die Vorgaben der Oberfläche. */
export async function loadSettings() {
  try {
    applySettings(await settingsIpc.get());
  } catch (e) {
    store.set({ message: `Einstellungen nicht lesbar: ${String(e)}` });
  }
  await migrateBrowserStorage();
  if (!watching) {
    watching = true;
    try {
      // „wie das System“ folgt dem Wechsel des Systems
      window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => current && current.ui.theme_mode === 0 && applySettings(current));
    } catch {
      // ohne matchMedia bleibt es bei der Wahl beim Start
    }
  }
}

/** Einstellungen ändern (Teilobjekt). Fehler beim Speichern erscheinen als Meldung; die Änderung gilt trotzdem. */
export async function changeSettings(patch: SettingsPatch): Promise<Settings> {
  try {
    const s = await settingsIpc.set(patch);
    applySettings(s);
    return s;
  } catch (e) {
    const msg = String(e);
    store.set({ message: msg });
    // die Meldung des Kerns sagt „gelten bis zum Ende der Sitzung“: dann Stand neu holen
    const s = await settingsIpc.get();
    applySettings(s);
    throw new Error(msg);
  }
}

/** Blattfarbe der Einstellungen wählen (0 hell, 1 dunkel, 2 wie Oberfläche); eine gewählte Vorlage wird freigegeben, damit die Farbe wirkt. */
export async function setPaperChoice(paper: number) {
  try {
    await changeSettings({ ui: { paper } });
  } catch {
    // die Meldung steht schon in der Statusleiste
  } finally {
    setSheetPref({ id: null });
  }
}

/** Pfadeinteilung (Spalten des Formulars als Hilfslinien) ein- oder ausschalten (Befehl `view.paths`). */
export function togglePaths() {
  if (!current) return;
  void changeSettings({ sheet: { show_paths: !current.sheet.show_paths } }).catch(() => undefined);
}

/** Blatt weiss/dunkel umschalten (Befehl `view.paper`): wird zur Wahl „hell“ oder „dunkel“ (nach der Vorlage, die gerade gilt). */
export function togglePaper() {
  const dark = effectiveTheme(getSheetPref(), store.get().paperDark).dark;
  void setPaperChoice(dark ? 0 : 1);
}
