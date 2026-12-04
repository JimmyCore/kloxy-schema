// Gemeinsamer Stand der SPS-Reiter: Übersicht des Kerns, gewählte Station, aufgeklappte Steckplätze, laufendes Ziehen.
// Alle vier Reiter (Steuerung, SPS-Katalog, SPS-Datenpunkte, SPS-Prüfung) lesen von hier; geändert wird nur über den Kern.

import { useSyncExternalStore } from "react";
import { execKernel } from "../commands/registry";
import { plc, type IoClass, type PlcOverview } from "../ipc_plc";

interface PlcState {
  ov: PlcOverview | null;
  error: string;
  /** gewählte Station (Ziel für „Stecken“ aus dem Katalog und „Automatisch belegen“) */
  sel: number | null;
  /** aufgeklappte Module: `station:slot` */
  open: Set<string>;
  /** zuletzt gemeldete Antwort des Kerns (für die Zeile unter dem Baum) */
  note: { ok: boolean; text: string } | null;
}

let state: PlcState = { ov: null, error: "", sel: null, open: new Set(), note: null };
const subs = new Set<() => void>();

function emit() {
  for (const f of subs) f();
}

export const plcStore = {
  get: () => state,
  set(p: Partial<PlcState>) {
    state = { ...state, ...p };
    emit();
  },
  subscribe(f: () => void) {
    subs.add(f);
    return () => subs.delete(f);
  },
};

export function usePlc<T>(pick: (s: PlcState) => T): T {
  return useSyncExternalStore(plcStore.subscribe, () => pick(state));
}

let loading: Promise<void> | null = null;

/** Übersicht neu holen (mehrere gleichzeitige Aufrufe teilen sich eine Anfrage). */
export function refresh(): Promise<void> {
  if (loading) return loading;
  loading = plc
    .overview()
    .then((ov) => {
      const sel = state.sel != null && ov.stations.some((s) => s.id === state.sel) ? state.sel : (ov.stations[0]?.id ?? null);
      plcStore.set({ ov, error: "", sel });
    })
    .catch((e) => plcStore.set({ error: String(e) }))
    .finally(() => {
      loading = null;
    });
  return loading;
}

/** Befehl `plc.*` ausführen, Antwort merken, Übersicht neu holen. */
export async function run(id: string, arg: string): Promise<boolean> {
  try {
    const r = await execKernel(id, arg);
    plcStore.set({ note: { ok: r.ok, text: r.message } });
    await refresh();
    return r.ok;
  } catch (e) {
    plcStore.set({ note: { ok: false, text: String(e) } });
    return false;
  }
}

export function toggleOpen(key: string) {
  const open = new Set(state.open);
  if (open.has(key)) open.delete(key);
  else open.add(key);
  plcStore.set({ open });
}

/** Kanalart des Herstellers bedient Datenpunktklasse (wie `msplc::Kind::serves`). */
export function serves(kind: string, cls: IoClass): boolean {
  switch (kind) {
    case "DI":
      return cls === "DI";
    case "DO":
    case "REL":
    case "TRIAC":
      return cls === "DO";
    case "AI":
      return cls === "AI";
    case "AO":
      return cls === "AO";
    case "UI":
      return cls === "AI" || cls === "DI";
    case "UIO":
      return cls === "DI" || cls === "DO";
    default:
      return false;
  }
}
