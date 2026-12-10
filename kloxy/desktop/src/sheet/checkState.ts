// Zustand der Prüf- und Simulationsansichten in der Oberfläche (nicht des Dokuments: das besitzt der Kern).
// Ein kleiner Speicher wie `state.ts`, getrennt davon, damit die Prüfansichten für sich stehen.

import { useSyncExternalStore } from "react";
import type { Findings, RevMarks, RevOpenAsk, SimView, StdRun } from "../check/ipc";

/** Farbe einer Art von Änderung (Marken im Blatt, Vergleich, Revisions-PDF). */
export const REV_COLORS: Record<string, string> = {
  neu: "#00a046",
  "Blatt neu": "#00a046",
  "geändert": "#eb8200",
  verschoben: "#1e6ee6",
  entfallen: "#d63031",
  "Blatt entfallen": "#d63031",
};

export interface CheckUi {
  /** Schema ist eingeschaltet: die Blätter zeigen die Potentiale */
  simOn: boolean;
  sim: SimView | null;
  /** Bereich, den „Bereich prüfen“ betrachtet (Blatt und Rahmen) */
  area: { page: number; rect: [number, number, number, number] } | null;
  /** Änderungen der Revision als Marken im Blatt zeigen */
  revMarksOn: boolean;
  /** Revision, deren Marken gezeigt werden ("" = die offene) */
  revMarksId: string;
  marks: RevMarks | null;
  /** Rückfrage beim Öffnen eines freigegebenen Schemas */
  ask: RevOpenAsk | null;
  /** Vergleich, den das Fenster zeigt: alter Stand (Revision) und Blatt */
  compare: { id: string; page: number } | null;
  /** was beim Schalten passiert ist (Ablauf im Fenster) */
  log: string[];
  /** Ergebnisse der Prüfungen unten; `stale`: das Schema hat sich seither geändert */
  std: StdRun | null;
  texts: Findings | null;
  pipes: Findings | null;
  devices: Findings | null;
  stale: { std: boolean; texts: boolean; pipes: boolean; devices: boolean };
  busy: { std: boolean; texts: boolean; pipes: boolean; devices: boolean };
  error: { std: string; texts: string; pipes: string; devices: string };
}

const initial: CheckUi = {
  simOn: false,
  sim: null,
  area: null,
  revMarksOn: false,
  revMarksId: "",
  marks: null,
  ask: null,
  compare: null,
  log: [],
  std: null,
  texts: null,
  pipes: null,
  devices: null,
  stale: { std: false, texts: false, pipes: false, devices: false },
  busy: { std: false, texts: false, pipes: false, devices: false },
  error: { std: "", texts: "", pipes: "", devices: "" },
};

type Listener = () => void;

class CheckStore {
  private state: CheckUi = initial;
  private listeners = new Set<Listener>();
  get = () => this.state;
  set = (patch: Partial<CheckUi>) => {
    this.state = { ...this.state, ...patch };
    for (const l of this.listeners) l();
  };
  subscribe = (l: Listener) => {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  };
  /** Alles zurücksetzen (anderes Schema geöffnet). */
  reset = () => this.set({ ...initial });
}

export const checkUi = new CheckStore();

export function useCheckUi<T>(select: (s: CheckUi) => T): T {
  return useSyncExternalStore(checkUi.subscribe, () => select(checkUi.get()));
}
