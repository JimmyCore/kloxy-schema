// Check views at the bottom: company standard, texts, pipe network and devices.
// The logic is in the core (`kxcore::{checks, standard}`).

import { check } from "../check/ipc";
import { showTab } from "../dock/actions";
import { afterChange } from "../project/projectUi";
import { checkUi } from "../sheet";
import { view } from "../state";
import { hasDoc, say } from "./checkCommon";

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

/** Check the company standard and show the tab. */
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

/** Check devices: pins drawn twice and part symbols without a device. */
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

/** Fix findings (`idx`: one, otherwise all) and check again. */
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

/** Jump to the place of a finding and select the objects. */
export function showFinding(f: { page: number; objs: number[]; at: [number, number] | null }) {
  const c = view.sheet;
  if (!c || f.page <= 0) return;
  c.scrollToPage(f.page);
  if (f.objs.length) c.setSelection(f.objs, f.page);
  if (f.at) c.focusOn(f.page, f.at, [f.at[0] - 10, f.at[1] - 10, f.at[0] + 10, f.at[1] + 10]);
}
