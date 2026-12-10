// Shared types of the sheet view (SheetController and its helper modules).

import type { PageInfo } from "../ipc";
import type { PageData } from "./decode";

/** State of a page in the view */
export interface Loaded {
  info: PageInfo;
  data: PageData | null;
  loading: boolean;
  /** frames of the locked objects (marked with a lock) */
  locks: [number, number, number, number][];
  /** frames of the symbols that belong to no device (marked with "?") */
  loose: [number, number, number, number][];
  /** pins (setting "always show"): open or connected */
  pins: { pt: [number, number]; connected: boolean }[];
  /** counter of the load requests: an older request must not overwrite a newer one */
  tok: number;
  /** timing of the last load */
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

/** Anchor of a zoom: the page point (`px`, `py`) stays at the screen spot (`ax`, `ay`). */
export interface Anchor {
  num: number;
  px: number;
  py: number;
  ax: number;
  ay: number;
}

/** Appends a number to a measurement series without it ever growing unbounded. */
export function pushCapped(a: number[], v: number, max = 2000) {
  a.push(v);
  if (a.length > max * 2) a.splice(0, max);
}
