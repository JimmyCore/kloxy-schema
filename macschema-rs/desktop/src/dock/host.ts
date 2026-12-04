// Hauptfenster als Gastgeber der gelösten Fenster: Anfragen annehmen (Befehle, Kernbefehle, KI-Abgleich, Blattansicht,
// Dock-Aktionen) und Einstellungsänderungen weitergeben. Getrennt von bridge.ts, damit die Brücke weder Befehlsregister
// noch KI kennt (keine Ringabhängigkeit).

import { syncAi } from "../ai/sync";
import { execKernel, runCommand } from "../commands/registry";
import { onSettings } from "../commands/settings";
import { view } from "../state";
import { runDockOp } from "./actions";
import { broadcastSettings, handle, startMainBridge } from "./bridge";
import { dropFromPanel } from "./drag";

let start: Promise<void> | null = null;

/** Einmal im Hauptfenster; weitere Aufrufe warten auf denselben Start (die Hörer stehen danach sicher). */
export function startDockHost(): Promise<void> {
  return (start ??= begin());
}

async function begin() {
  handle("run", (id: string) => runCommand(id));
  handle("exec", (id: string, arg: string | null) => execKernel(id, arg ?? undefined));
  handle("syncAi", () => syncAi());
  // Aufruf an die Blattansicht (Sprung, Auswahl, Schattenbild …); Rückgabewerte bleiben hier
  handle("sheet", (method: string, args: unknown[]) => {
    const c = view.sheet as unknown as Record<string, unknown> | null;
    const f = c?.[method];
    if (typeof f === "function") (f as (...a: unknown[]) => unknown).apply(c, Array.isArray(args) ? args : []);
    return null;
  });
  handle("dock", (op: string, ...a: unknown[]) => (op === "drop" ? dropFromPanel(a[0] as string, a[1] as string) : runDockOp(op, ...a)));
  onSettings(broadcastSettings);
  await startMainBridge();
}
