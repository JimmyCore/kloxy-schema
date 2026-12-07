// Welches Fenster bin ich? Das Hauptfenster heisst `main`, gelöste Reiter laufen in Fenstern `panel-…`, gelöste
// Blatt-Tabs in Fenstern `blatt-…` (gleiche App, gleicher Kern). Der Name kommt von Tauri selbst (kein URL-Parameter nötig).

import { emitTo } from "@tauri-apps/api/event";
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
/** Dieses Fenster zeigt einen gelösten Blatt-Tab (eine Blattansicht, keine Befehlszeile). */
export const IS_SHEET_WIN = WINDOW_LABEL.startsWith("blatt-");
/** Nicht das Hauptfenster: Zustand, Befehle und Dialoge gehören dem Hauptfenster (dock/bridge.ts). */
export const IS_PANEL = WINDOW_LABEL.startsWith("panel-") || IS_SHEET_WIN;

/** Lage und Grösse an das Hauptfenster melden (physische Pixel, Ereignis `ui-geom`), damit es das Fenster beim nächsten
 *  Start dorthin legt. */
async function reportGeometry() {
  const w = getCurrentWindow();
  try {
    if (await w.isMinimized()) return;
    const [p, s] = await Promise.all([w.outerPosition(), w.innerSize()]);
    // minimiert meldet Windows -32000: nicht merken
    if (p.x < -10000 || p.y < -10000 || s.width < 50 || s.height < 50) return;
    await emitTo("main", "ui-geom", { label: WINDOW_LABEL, rect: { x: p.x, y: p.y, w: s.width, h: s.height } });
  } catch {
    // ohne Fensterangaben: nichts merken
  }
}

/** Gebündelte Meldung der Lage (300 ms nach dem letzten Verschieben oder Ziehen der Grösse). */
export function reportGeometryLater() {
  let timer: number | undefined;
  const report = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => void reportGeometry(), 300);
  };
  report.cancel = () => window.clearTimeout(timer);
  return report;
}
