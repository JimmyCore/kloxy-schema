// Gemeinsame Typen und Masse der Blattansicht (SheetController und seine Hilfsmodule).

import type { PageInfo } from "../ipc";
import type { PageData } from "./decode";

/** Höhe der Blattbeschriftung über dem Blatt */
export const LABEL_H = 30;
/** Abstand zwischen zwei Blättern */
export const GAP = 28;
/** Rand der Ansicht */
export const MARGIN = 28;

/** Zustand eines Blatts in der Ansicht */
export interface Loaded {
  info: PageInfo;
  data: PageData | null;
  loading: boolean;
  /** Rahmen der gesperrten Objekte (Kennzeichnung mit Schloss) */
  locks: [number, number, number, number][];
  /** Anschlusspunkte (Einstellung „immer anzeigen“): frei oder belegt */
  pins: { pt: [number, number]; connected: boolean }[];
  /** Zähler der Ladeaufträge: ein älterer Auftrag darf einen neueren nicht überschreiben */
  tok: number;
  /** Zeitmessung des letzten Ladens */
  fetchMs: number;
  decodeMs: number;
}

export interface Metrics {
  rtt: number[];
  coreUs: number[];
  overlayMs: number[];
  renderMs: number[];
  frameMs: number[];
}

export interface Slot {
  num: number;
  top: number;
  left: number;
  w: number;
  h: number;
}

/** Bezugspunkt eines Zooms: der Blattpunkt (`px`, `py`) bleibt an der Bildschirmstelle (`ax`, `ay`). */
export interface Anchor {
  num: number;
  px: number;
  py: number;
  ax: number;
  ay: number;
}

/** Zahl an eine Messreihe hängen, ohne dass sie je unbegrenzt wächst. */
export function pushCapped(a: number[], v: number, max = 2000) {
  a.push(v);
  if (a.length > max * 2) a.splice(0, max);
}
