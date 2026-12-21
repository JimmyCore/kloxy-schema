// Shared PLC state for the controller, catalogue, data points and checks.

import { useSyncExternalStore } from "react";
import { execKernel } from "../commands/registry";
import { plc, type IoClass, type PlcOverview } from "./ipc";

interface PlcState {
  ov: PlcOverview | null;
  error: string;
  // Selected station for insertion and allocation.
  sel: number | null;
  // Expanded modules by station and slot.
  open: Set<string>;
  // Last response displayed below the tree.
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
let requested = 0;

/** If selection changes during a read, discard that snapshot and serve the latest request. */
export function refresh(): Promise<void> {
  requested++;
  if (!loading) loading = readOverview();
  return loading;
}

async function readOverview(): Promise<void> {
  try {
    let current: number;
    do {
      current = requested;
      try {
        const ov = await plc.overview();
        if (current !== requested) continue;
        const sel = state.sel != null && ov.stations.some((s) => s.id === state.sel) ? state.sel : (ov.stations[0]?.id ?? null);
        plcStore.set({ ov, error: "", sel });
      } catch (e) {
        if (current === requested) plcStore.set({ ov: null, error: String(e) });
      }
    } while (current !== requested);
  } finally {
    loading = null;
  }
}

// Run the command and refresh the overview.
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

// Match a manufacturer channel kind to a data point class.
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
