// KI-Zustand aus dem Kern: bei jedem Ereignis „ai“ das Zustandsbild holen, geänderte Blätter neu laden.

import { listen } from "@tauri-apps/api/event";
import { core, type AiSnapshot } from "../ipc";
import { refreshProject } from "../project/sync";
import { anyPanelFocused, remote } from "../dock/bridge";
import { IS_PANEL } from "../dock/win";
import { applyFlags, refreshSheets, store, view } from "../state";
import { needsYou } from "./TaskList";
import { syncPages } from "../commands/registry";

let busy = false;
let again = false;

export async function syncAi() {
  // ein gelöstes Fenster holt den Schnappschuss nie selbst (er leert die Liste geänderter Blätter): das Hauptfenster gleicht ab
  if (IS_PANEL) {
    await remote?.call("syncAi").catch(() => undefined);
    return;
  }
  if (busy) {
    again = true;
    return;
  }
  busy = true;
  try {
    do {
      again = false;
      const snap = await core.aiSnapshot();
      const before = store.get().ai;
      store.set({ ai: snap });
      if (before) notifyChanges(before, snap);
      applyFlags(snap.flags);
      const c = view.sheet;
      // ein Agent hat ein Blatt angelegt (Vorschlag) oder ein Vorschlag mit neuem Blatt ist verworfen: Blattliste nachführen
      const known = new Set(store.get().pages.map((p) => p.num));
      const proposalChanged = (before?.proposal?.session ?? null) !== (snap.proposal?.session ?? null);
      if (snap.pages || snap.changed.some((n) => !known.has(n)) || (proposalChanged && snap.changed.length)) await syncPages().catch(() => undefined);
      if (c) {
        if (snap.changed.length) {
          refreshSheets(snap.changed, snap.gen);
          refreshProject();
        }
        c.setProposal(snap.proposal ? { page: snap.proposal.page, from: snap.proposal.new_from } : null);
        c.setAgentPointers(snap.pointers);
        // kloxy zeigt ein Blatt: hinspringen, liegt dort ein Vorschlag, ihn markieren
        if (snap.goto != null) {
          const g = snap.goto;
          if (snap.proposal && snap.proposal.page === g) void c.focusProposal(g, snap.proposal.new_from);
          else c.scrollToPage(g);
        }
      }
    } while (again);
  } finally {
    busy = false;
  }
}

/** Windows-Benachrichtigung, wenn ein Auftrag fertig wird oder dich braucht, solange das Fenster nicht vorne ist (K4).
 *  Nur Aufträge, keine Unteraufträge (die meldet ihr Auftrag). Mehrere auf einmal: eine Meldung. */
function notifyChanges(before: AiSnapshot, now: AiSnapshot) {
  if (!now.notify || document.hasFocus() || anyPanelFocused()) return;
  const hits: string[] = [];
  for (const t of now.tasks) {
    if (t.parent != null) continue;
    const old = before.tasks.find((x) => x.id === t.id);
    if (!old) continue;
    const doneNow = t.status === "fertig" && old.status !== "fertig";
    const needNow = needsYou(t) && (!needsYou(old) || old.need !== t.need);
    if (doneNow) hits.push(`„${t.title || "Auftrag"}“ ist fertig.`);
    else if (needNow) hits.push(`„${t.title || "Auftrag"}“ braucht dich: ${t.need}.`);
  }
  if (hits.length === 0) return;
  const title = hits.length === 1 ? "kloxy.ai" : `kloxy.ai (${hits.length} Aufträge)`;
  void core.aiNotify(title, hits.join("\n")).catch(() => undefined);
}

export async function startAiSync() {
  // das gezeigte Blatt dem Kern melden: Aufträge (auch die von kloxy) und Befehle ohne Auswahl wirken dort
  let shown = -1;
  store.subscribe(() => {
    const p = store.get().page;
    if (p !== shown && p > 0) {
      shown = p;
      void core.setPage(p).catch(() => undefined);
    }
  });
  void core.aiSetClock(-new Date().getTimezoneOffset()).catch(() => undefined);
  await listen("ai", () => void syncAi());
  await syncAi();
}
