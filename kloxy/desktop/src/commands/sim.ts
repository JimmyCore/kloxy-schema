// Simulation ("Schema einschalten") in the UI: colouring in the sheet, clicks on devices, area check.
// The logic is in the core (`kxcore::sim`).

import { check, type SimView } from "../check/ipc";
import { checkUi } from "../sheet";
import { openPanel } from "../shell/panels/open";
import { store, view } from "../state";
import { hasDoc, say } from "./checkCommon";
import { runCommand } from "./registry";

/** Apply the colouring: UI state and the sheets. */
function applySim(v: SimView | null) {
  checkUi.set({ simOn: !!v?.on, sim: v });
  const c = view.sheet;
  if (!c) return;
  c.onSimClick = (page, x, y, tol, force) => void simClick(page, x, y, tol, force);
  c.setSim(v);
}

function logLine(text: string) {
  if (!text) return;
  const log = [...checkUi.get().log, text];
  checkUi.set({ log: log.slice(-200) });
  say(text);
}

/** Counter of simulation requests: each request that may change the state invalidates older answers still in flight. */
let simSeq = 0;

/** Make answers of requests started so far stale. */
export function invalidateSim() {
  simSeq++;
}

/** Switch the schematic on or off (toggle when no value is given). */
export async function toggleSim(on?: boolean) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  const want = on ?? !checkUi.get().simOn;
  const mine = ++simSeq;
  try {
    // Switching on: only the select tool, otherwise clicks would also operate a drawing tool
    if (want && store.get().tool !== "select") runCommand("tool.select");
    const v = await check.simSet(want);
    if (mine !== simSeq) return;
    applySim(v);
    say(want ? "Schema eingeschaltet: Klick auf Taster oder Schalter betätigt, auf Sicherung schaltet aus, Alt+Klick erzwingt einen Kontakt, Klick auf eine Leitung zeigt ihr Potential." : "Schema ausgeschaltet.");
    if (want) openPanel("sim.panel");
  } catch (e) {
    say(String(e));
  }
}

export async function simReset() {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  const mine = ++simSeq;
  try {
    const v = await check.simReset();
    if (mine !== simSeq) return;
    applySim(v);
    checkUi.set({ log: [] });
    say("Simulation zurückgesetzt: alle Taster los, Sicherungen ein, nichts erzwungen.");
  } catch (e) {
    say(String(e));
  }
}

/** Click on the sheet while the schematic is on. */
async function simClick(page: number, x: number, y: number, tol: number, force: boolean) {
  const mine = ++simSeq;
  try {
    const r = await check.simPointer(page, x, y, tol, force);
    if (mine === simSeq) applySim(r.view);
    if (r.click.message) logLine(r.click.message);
  } catch (e) {
    say(String(e));
  }
}

/** Operate a device from the window's list. */
export async function simOperate(sym: number, page: number, force: boolean) {
  const mine = ++simSeq;
  try {
    const r = await check.simOperate(sym, page, force);
    if (mine === simSeq) applySim(r.view);
    if (r.click.message) logLine(r.click.message);
  } catch (e) {
    say(String(e));
  }
}

export async function simTimerElapsed(sym: number) {
  const mine = ++simSeq;
  try {
    const v = await check.simTimerElapsed(sym);
    if (mine === simSeq) applySim(v);
    logLine("Zeit abgelaufen.");
  } catch (e) {
    say(String(e));
  }
}

/** After a change to the schematic: the colouring follows the new state. */
export async function refreshSim() {
  if (!checkUi.get().simOn) return;
  const mine = ++simSeq;
  try {
    const v = await check.simView();
    // an older answer must neither colour a schematic switched off in the meantime nor overwrite a newer state
    const now = checkUi.get();
    if (mine !== simSeq || !now.simOn || (now.sim && v.gen < now.sim.gen)) return;
    applySim(v);
  } catch {
    // no colouring without the core
  }
}

/** Check area: the area of the selection is examined, the schematic switched on and the window opened. */
export async function areaCheck() {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  try {
    const a = await check.simArea();
    if (!a) return say("Bereich prüfen: zuerst den Bereich mit einem Auswahlrahmen markieren (z. B. eine Spulenschaltung).");
    setArea({ page: a[0], rect: a[1] });
    if (!checkUi.get().simOn) {
      const mine = ++simSeq;
      if (store.get().tool !== "select") runCommand("tool.select");
      const v = await check.simSet(true);
      if (mine === simSeq) applySim(v);
    }
    const c = view.sheet;
    c?.focusOn(a[0], [(a[1][0] + a[1][2]) / 2, (a[1][1] + a[1][3]) / 2], a[1]);
    openPanel("sim.panel");
    store.set({ message: "Bereich prüfen: Geräte im Fenster oder im Blatt bedienen." });
  } catch (e) {
    say(String(e));
  }
}

export function setArea(a: { page: number; rect: [number, number, number, number] } | null) {
  checkUi.set({ area: a });
  view.sheet?.setAreaBox(a);
}

/** Context menu of a wire: switch the schematic on (if needed) and show the potential at this point. */
export async function showPotentialAt(page: number, x: number, y: number) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  if (!checkUi.get().simOn) await toggleSim(true);
  await simClick(page, x, y, 5 / (view.sheet?.zoom ?? 1), false);
}
