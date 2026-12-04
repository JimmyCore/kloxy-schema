// Welches Fenster bin ich? Das Hauptfenster heisst `main`, gelöste Reiter laufen in Fenstern `panel-…` (gleiche App,
// gleicher Kern). Der Name kommt von Tauri selbst (kein URL-Parameter nötig).

import { getCurrentWindow } from "@tauri-apps/api/window";

function label(): string {
  try {
    return getCurrentWindow().label;
  } catch {
    // ohne Tauri (Vorschau im Browser): Hauptfenster
    return "main";
  }
}

export const WINDOW_LABEL = label();
/** Dieses Fenster zeigt gelöste Reiter (kein Blatt, keine Befehlszeile). */
export const IS_PANEL = WINDOW_LABEL.startsWith("panel-");
