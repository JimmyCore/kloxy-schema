// Pegel für die Sprachwolke: das Mikrofon (Pegel vom Kern, 0 … 1) und die eigene Stimme (Analyse der Ausgabe in
// `speech.ts`) melden hier ihren Wert; die Wolke liest ihn in jedem Bild. Kein React-Zustand, damit 60 Bilder pro
// Sekunde nichts neu zeichnen ausser der Leinwand.

export type OrbMode = "idle" | "listen" | "think" | "speak";

/** Pegel 0 … 1 und Anteil hoher Töne 0 … 1 (Zischlaute: die Oberfläche kräuselt sich stärker). */
export interface Levels {
  level: number;
  high: number;
}

let input = 0;
let output: (() => Levels) | null = null;

/** Pegel des Mikrofons (dB-Skala wie die Statuszeile). */
export function setInputLevel(v: number) {
  input = Number.isFinite(v) ? Math.min(Math.max(v, 0), 1) : 0;
}

/** Quelle für den Pegel der Ausgabe, solange gesprochen wird; `null` = still. */
export function setOutputProbe(fn: (() => Levels) | null) {
  output = fn;
}

export function readLevels(mode: OrbMode): Levels {
  if (mode === "listen") return { level: input, high: input * 0.5 };
  if (mode === "speak" && output) return output();
  return { level: 0, high: 0 };
}
