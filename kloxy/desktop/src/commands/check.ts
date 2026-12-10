// Prüfen und Simulation in der Oberfläche: Schema einschalten (Färbung im Blatt, Klicks), Revisionsmarken, die
// Prüfansichten unten (Standard, Texte, Rohrnetz), Revisions-PDF und SVG. Die Logik liegt im Kern
// (`kxcore::{checks, standard, sim, revview}`); hier steht, was Ansicht, Dialoge und Meldungen brauchen.

import { save } from "@tauri-apps/plugin-dialog";
import { core } from "../ipc";
import { check, type SimView } from "../check/ipc";
import { showTab } from "../dock/actions";
import { changeHooks } from "../project/sync";
import { afterChange } from "../project/projectUi";
import { checkUi } from "../sheet";
import { store, view } from "../state";
import { runCommand } from "./registry";

const say = (message: string) => store.set({ message });

function curPage(): number {
  return store.get().page || store.get().pages[0]?.num || 0;
}

const hasDoc = () => !!store.get().docName;

// ================================================================== Schema einschalten

/** Färbung übernehmen: Zustand der Oberfläche und die Blätter. */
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

/** Zähler der Simulationsanfragen: jede Anfrage, die den Stand ändern darf, macht ältere, noch laufende Antworten ungültig. */
let simSeq = 0;

/** Schema ein- oder ausschalten (ohne Angabe umschalten). */
export async function toggleSim(on?: boolean) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  const want = on ?? !checkUi.get().simOn;
  const mine = ++simSeq;
  try {
    // Einschalten: nur das Auswahl-Werkzeug, sonst bedienen Klicks nebenbei ein Zeichenwerkzeug
    if (want && store.get().tool !== "select") runCommand("tool.select");
    const v = await check.simSet(want);
    if (mine !== simSeq) return;
    applySim(v);
    say(want ? "Schema eingeschaltet: Klick auf Taster oder Schalter betätigt, auf Sicherung schaltet aus, Alt+Klick erzwingt einen Kontakt, Klick auf eine Leitung zeigt ihr Potential." : "Schema ausgeschaltet.");
    if (want) store.set({ panel: "sim.panel" });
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

/** Klick auf das Blatt bei eingeschaltetem Schema. */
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

/** Gerät aus der Liste des Fensters bedienen. */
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

/** Nach einer Änderung am Schema: die Färbung folgt dem neuen Stand. */
async function refreshSim() {
  if (!checkUi.get().simOn) return;
  const mine = ++simSeq;
  try {
    const v = await check.simView();
    // eine ältere Antwort darf weder ein inzwischen ausgeschaltetes Schema wieder färben noch einen neueren Stand überschreiben
    const now = checkUi.get();
    if (mine !== simSeq || !now.simOn || (now.sim && v.gen < now.sim.gen)) return;
    applySim(v);
  } catch {
    // ohne Kern keine Färbung
  }
}

/** Bereich prüfen: der Bereich der Auswahl wird betrachtet, das Schema eingeschaltet, das Fenster geöffnet. */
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
    store.set({ panel: "sim.panel", message: "Bereich prüfen: Geräte im Fenster oder im Blatt bedienen." });
  } catch (e) {
    say(String(e));
  }
}

export function setArea(a: { page: number; rect: [number, number, number, number] } | null) {
  checkUi.set({ area: a });
  view.sheet?.setAreaBox(a);
}

// ================================================================== Revisionen auf dem Blatt

let marksSeq = 0;

export async function refreshMarks() {
  const u = checkUi.get();
  const mine = ++marksSeq;
  if (!u.revMarksOn) {
    view.sheet?.setRevMarks(null);
    return;
  }
  try {
    const m = await check.revMarks(u.revMarksId || undefined);
    // zwischenzeitlich ausgeschaltet oder eine neuere Anfrage gestartet: die Antwort ist veraltet
    const now = checkUi.get();
    if (mine !== marksSeq || !now.revMarksOn || now.revMarksId !== u.revMarksId) return m;
    checkUi.set({ marks: m });
    view.sheet?.setRevMarks(m);
    return m;
  } catch (e) {
    say(String(e));
  }
}

/** Änderungen der Revision als Farbmarken im Blatt zeigen oder verbergen. */
export async function toggleRevMarks(on?: boolean) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  const want = on ?? !checkUi.get().revMarksOn;
  checkUi.set({ revMarksOn: want });
  const m = await refreshMarks();
  if (!want) return say("Änderungsmarken ausgeblendet.");
  say(m && m.marks.length ? `Änderungsmarken: ${m.marks.length} Änderungen (Index ${m.index}${m.open ? ", offen" : ""}). neu grün, geändert orange, verschoben blau, entfallen rot.` : m?.message || "Keine Änderungen zu markieren.");
}

/** Das Schema wurde geöffnet: alles zurücksetzen und bei einem freigegebenen Stand fragen, ob eine Revision beginnt. */
export async function afterOpen() {
  simSeq++;
  marksSeq++;
  checkUi.reset();
  const c = view.sheet;
  c?.setSim(null);
  c?.setRevMarks(null);
  c?.setAreaBox(null);
  if (!hasDoc()) return;
  try {
    const a = await check.revOpenAsk();
    if (a.ask) {
      checkUi.set({ ask: a });
      store.set({ panel: "rev.ask" });
    }
  } catch {
    // ohne Revisionen keine Rückfrage
  }
}

// ================================================================== Prüfansichten unten

type Which = "std" | "texts" | "pipes" | "devices";

const TABS: Record<Which, string> = { std: "standard", texts: "texte", pipes: "rohrnetz", devices: "geraetecheck" };

function busy(w: Which, on: boolean) {
  const u = checkUi.get();
  checkUi.set({ busy: { ...u.busy, [w]: on }, error: { ...u.error, [w]: on ? "" : u.error[w] } });
}

function fail(w: Which, e: unknown) {
  const u = checkUi.get();
  checkUi.set({ busy: { ...u.busy, [w]: false }, error: { ...u.error, [w]: String(e) } });
}

function fresh(w: Which) {
  const u = checkUi.get();
  checkUi.set({ stale: { ...u.stale, [w]: false }, busy: { ...u.busy, [w]: false }, error: { ...u.error, [w]: "" } });
}

/** Firmenstandard prüfen und den Reiter zeigen. */
export async function runStd(show = true) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  if (show) showTab(TABS.std);
  busy("std", true);
  try {
    const r = await check.stdRun();
    checkUi.set({ std: r });
    fresh("std");
    say(!r.info.exists ? "Noch kein Firmenstandard: Regeln im Fenster „Firmenstandard“ anlegen." : r.findings.length ? `Standard: ${r.findings.length} Befunde, ${r.fixable} davon korrigierbar.` : `Standard „${r.info.name}“ (Version ${r.info.version}): entspricht dem Standard.`);
  } catch (e) {
    fail("std", e);
  }
}

export async function runTexts(show = true) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  if (show) showTab(TABS.texts);
  busy("texts", true);
  try {
    const r = await check.chanCheck();
    checkUi.set({ texts: r });
    fresh("texts");
    say(r.note || (r.items.length ? `Kanaltexte: ${r.items.length} Befunde.` : "Kanaltexte: keine Befunde."));
  } catch (e) {
    fail("texts", e);
  }
}

export async function runPipes(show = true) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  if (show) showTab(TABS.pipes);
  busy("pipes", true);
  try {
    const r = await check.pipeCheck();
    checkUi.set({ pipes: r });
    fresh("pipes");
    say(r.note || (r.items.length ? `Rohrnetz: ${r.items.length} Befunde.` : "Rohrnetz: keine Befunde."));
  } catch (e) {
    fail("pipes", e);
  }
}

/** Geräte prüfen: doppelt gezeichnete Anschlüsse und Teilsymbole ohne Gerät. */
export async function runDevices(show = true) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  if (show) showTab(TABS.devices);
  busy("devices", true);
  try {
    const r = await check.deviceCheck();
    checkUi.set({ devices: r });
    fresh("devices");
    say(r.note || (r.items.length ? `Geräte: ${r.items.length} Befunde.` : "Geräte: keine Befunde."));
  } catch (e) {
    fail("devices", e);
  }
}

/** Befunde korrigieren (`idx`: einen, sonst alle) und danach neu prüfen. */
export async function fixFindings(w: "std" | "texts", idx?: number) {
  const u = checkUi.get();
  const gen = w === "std" ? u.std?.gen : u.texts?.gen;
  if (gen === undefined) return;
  try {
    const r = w === "std" ? await check.stdFix(gen, idx) : await check.chanFix(gen, idx);
    await afterChange(r);
    if (!r.ok) say(r.message);
  } catch (e) {
    say(String(e));
  }
  await (w === "std" ? runStd(false) : runTexts(false));
}

/** Zum Ort eines Befunds springen und die Objekte wählen. */
export function showFinding(f: { page: number; objs: number[]; at: [number, number] | null }) {
  const c = view.sheet;
  if (!c || f.page <= 0) return;
  c.scrollToPage(f.page);
  if (f.objs.length) c.setSelection(f.objs, f.page);
  if (f.at) c.focusOn(f.page, f.at, [f.at[0] - 10, f.at[1] - 10, f.at[0] + 10, f.at[1] + 10]);
}

// ================================================================== Nach Änderungen am Schema

changeHooks.push(() => {
  const u = checkUi.get();
  checkUi.set({ stale: { std: u.std !== null, texts: u.texts !== null, pipes: u.pipes !== null, devices: u.devices !== null } });
  void refreshSim();
  void refreshMarks();
});

// ================================================================== Ausgabe

async function guard(f: () => Promise<void>) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  try {
    await f();
  } catch (e) {
    say(String(e));
  }
}

/** Das Blatt in der Mitte der Ansicht als SVG. */
export const exportSvg = () =>
  guard(async () => {
    const page = curPage();
    const path = await save({ title: "SVG speichern", defaultPath: await core.outputName(page, "svg"), filters: [{ name: "SVG", extensions: ["svg"] }] });
    if (!path) return;
    await check.exportSvg(path, page);
    say(`SVG gespeichert (Blatt ${page}): ${path}`);
  });

/** Revisions-PDF: Änderungsliste und die geänderten Blätter mit Wolken (offene Revision, sonst die letzte freigegebene). */
export const exportRevPdf = (id?: string) =>
  guard(async () => {
    const path = await save({ title: "Revisions-PDF speichern", defaultPath: await check.revPdfName(id), filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!path) return;
    say("Revisions-PDF wird erstellt …");
    const [n, index] = await check.exportRevPdf(path, id);
    say(`Revisions-PDF (Index ${index}): ${n} Seiten → ${path}`);
  });

/** Kontextmenü einer Leitung: Schema einschalten (falls nötig) und das Potential an dieser Stelle zeigen. */
export async function showPotentialAt(page: number, x: number, y: number) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  if (!checkUi.get().simOn) await toggleSim(true);
  await simClick(page, x, y, 5 / (view.sheet?.zoom ?? 1), false);
}
