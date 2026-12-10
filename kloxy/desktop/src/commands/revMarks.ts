// Revision marks on the sheet: show the changes of a revision as colour marks.

import { check } from "../check/ipc";
import { checkUi } from "../sheet";
import { view } from "../state";
import { hasDoc, say } from "./checkCommon";

let marksSeq = 0;

/** Make answers of requests started so far stale. */
export function invalidateMarks() {
  marksSeq++;
}

export async function refreshMarks() {
  const u = checkUi.get();
  const mine = ++marksSeq;
  if (!u.revMarksOn) {
    view.sheet?.setRevMarks(null);
    return;
  }
  try {
    const m = await check.revMarks(u.revMarksId || undefined);
    // switched off in the meantime or a newer request started: the answer is stale
    const now = checkUi.get();
    if (mine !== marksSeq || !now.revMarksOn || now.revMarksId !== u.revMarksId) return m;
    checkUi.set({ marks: m });
    view.sheet?.setRevMarks(m);
    return m;
  } catch (e) {
    say(String(e));
  }
}

/** Show or hide the changes of the revision as colour marks in the sheet. */
export async function toggleRevMarks(on?: boolean) {
  if (!hasDoc()) return say("Kein Schema geöffnet.");
  const want = on ?? !checkUi.get().revMarksOn;
  checkUi.set({ revMarksOn: want });
  const m = await refreshMarks();
  if (!want) return say("Änderungsmarken ausgeblendet.");
  say(m && m.marks.length ? `Änderungsmarken: ${m.marks.length} Änderungen (Index ${m.index}${m.open ? ", offen" : ""}). neu grün, geändert orange, verschoben blau, entfallen rot.` : m?.message || "Keine Änderungen zu markieren.");
}
