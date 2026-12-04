// Leitstand (K4, docs/ki-agenten-konzept.md 3.6): Reiter „Aufträge“ im unteren Bereich. Alle Aufträge des Schemas als
// Tabelle mit Baum (Unteraufträge eingerückt), Werkzeugleiste (Öffnen, Anhalten, Übernehmen, Verwerfen) und Tagessumme rechts
// in derselben Leiste (der untere Bereich ist niedrig, jede Zeile zählt).
// Klick wählt, Doppelklick oder Enter öffnet den Auftrag in der KI-Spalte. Zustand als Zeichen und Wort, keine Farbpunkte.

import { useMemo, useState } from "react";
import { core, type AiSnapshot, type AiTask } from "../ipc";
import { showTab } from "../dock/actions";
import { store, useUi } from "../state";
import { modeLabel } from "./Cards";
import { syncAi } from "./sync";
import { GLYPH, WORD, needsYou, waitsOnOthers, when } from "./TaskList";

/** Reihenfolge: braucht dich, läuft (auch „wartet auf Unteraufträge“), dann nach letzter Änderung. */
function rank(t: AiTask) {
  return needsYou(t) ? 0 : t.status === "arbeitet" || waitsOnOthers(t) ? 1 : 2;
}

export function openTaskInColumn(t: { id: number; agent: number }) {
  store.set({ aiTask: t.id, aiList: false, agent: t.agent });
  showTab("chat");
}

const money = (c: number) => `${c.toFixed(2)} $`;

export function Leitstand() {
  const ai = useUi((s) => s.ai);
  const current = useUi((s) => s.aiTask);
  const [sel, setSel] = useState<number | null>(null);
  const [closed, setClosed] = useState<Set<number>>(new Set());
  const [q, setQ] = useState("");
  const [err, setErr] = useState("");

  const rows = useMemo(() => {
    if (!ai) return [];
    const needle = q.trim().toLowerCase();
    const top = ai.tasks
      .filter((t) => t.parent == null && (!needle || `${t.title} ${t.last}`.toLowerCase().includes(needle)))
      .sort((a, b) => rank(a) - rank(b) || b.updated - a.updated);
    return top.flatMap((p) => {
      const kids = ai.tasks.filter((c) => c.parent === p.id);
      return [{ t: p, depth: 0, kids: kids.length }, ...(closed.has(p.id) ? [] : kids.map((c, i) => ({ t: c, depth: i === kids.length - 1 ? 2 : 1, kids: 0 })))];
    });
  }, [ai, q, closed]);

  if (!ai) return <div className="sg-muted" style={{ padding: 12 }}>KI wird geladen …</div>;
  const name = (id: number) => ai.agents.find((a) => a.id === id)?.name ?? "Agent";
  const chosen = ai.tasks.find((t) => t.id === sel) ?? null;
  const owner = proposalOwner(ai, chosen);

  const run = async (f: () => Promise<unknown>) => {
    setErr("");
    try {
      const r = await f();
      if (typeof r === "string" && r) store.set({ message: r });
    } catch (e) {
      setErr(String(e));
    }
    void syncAi();
  };
  const open = (t: AiTask) => openTaskInColumn(t);
  const toggle = (id: number) => setClosed((c) => { const n = new Set(c); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  const day = ai.day;
  const shown = rows.filter((r) => r.depth === 0).length;

  return (
    <div className="ls" onKeyDown={(e) => { if (e.key === "Enter" && chosen) open(chosen); }}>
      <div className="ls-bar">
        <button type="button" className="sg-btn" disabled={!chosen} onClick={() => chosen && open(chosen)} title="Auftrag in der KI-Spalte öffnen (Doppelklick, Enter)">Öffnen</button>
        <button type="button" className="sg-btn" disabled={!chosen || chosen.status !== "arbeitet"} onClick={() => chosen && void run(() => core.aiStop(chosen.id))} title="Den Agenten anhalten. Ein Vorschlag bleibt stehen.">Anhalten</button>
        <span className="ls-sep" />
        <button type="button" className="sg-btn" disabled={!owner} onClick={() => void run(() => core.aiDecide(true))} title="Den Vorschlag dieses Auftrags übernehmen (ein Rückgängig-Schritt)">Übernehmen</button>
        <button type="button" className="sg-btn" disabled={!owner} onClick={() => void run(() => core.aiDecide(false))} title="Den Vorschlag dieses Auftrags verwerfen">Verwerfen</button>
        <input className="sg-input ls-search" type="search" value={q} placeholder="Filtern …" aria-label="Aufträge filtern" onChange={(e) => setQ(e.target.value)} />
        <span className="sg-muted ls-err" title={err}>{err}</span>
        <span className="sg-muted ls-day" title={`${shown === 1 ? "1 Auftrag" : `${shown} Aufträge`} in diesem Schema. Die Tagessumme zählt alle Aufträge aller Schemas seit Mitternacht.`}>
          heute <b>{money(day.cost)}</b>
          {day.limit > 0 ? ` von ${money(day.limit)}` : ""}
        </span>
      </div>
      <div className="ls-body">
        {rows.length === 0 ? (
          <div className="sg-muted" style={{ padding: 12 }}>{ai.tasks.length === 0 ? "Noch keine Aufträge in diesem Schema. Ein Auftrag entsteht, sobald du der KI etwas schreibst." : "Nichts gefunden."}</div>
        ) : (
          <table className="sg-table ls-table" role="treegrid" aria-label="Aufträge">
            <thead>
              <tr>
                <th>Auftrag</th>
                <th style={{ width: 120 }}>Agent</th>
                <th style={{ width: 104 }}>Modus</th>
                <th style={{ width: 190 }}>Zustand</th>
                <th style={{ width: 64 }}>Blätter</th>
                <th style={{ width: 70 }}>Schritte</th>
                <th style={{ width: 70, textAlign: "right" }}>Kosten</th>
                <th style={{ width: 56, textAlign: "right" }}>Zeit</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(({ t, depth, kids }) => (
                <tr
                  key={t.id}
                  aria-level={depth === 0 ? 1 : 2}
                  aria-selected={t.id === sel}
                  className={`${t.id === sel ? "is-selected" : ""}${t.id === current ? " is-current" : ""}`}
                  onClick={() => setSel(t.id)}
                  onDoubleClick={() => open(t)}
                  title={t.last}
                >
                  <td className="ls-name">
                    {depth === 0 ? (
                      <span className="ls-twisty" role={kids ? "button" : undefined} aria-label={kids ? (closed.has(t.id) ? "Unteraufträge zeigen" : "Unteraufträge verbergen") : undefined} onClick={(e) => { if (!kids) return; e.stopPropagation(); toggle(t.id); }}>
                        {kids ? (closed.has(t.id) ? "▸" : "▾") : ""}
                      </span>
                    ) : (
                      <span className="ls-twisty ls-branch">{depth === 2 ? "└" : "├"}</span>
                    )}
                    <span className={t.id === current ? "is-b" : ""}>{t.pinned ? "▪ " : ""}{t.title || "Ohne Titel"}</span>
                    {kids > 0 && closed.has(t.id) && <span className="sg-muted">, {kids} Unteraufträge</span>}
                  </td>
                  <td>{name(t.agent)}</td>
                  <td>{t.parent == null ? modeLabel(t.mode) : "–"}</td>
                  <td>
                    <span className="ls-state">
                      <span className="tl-st" aria-hidden="true">{needsYou(t) ? "!" : GLYPH[t.status]}</span>
                      <span>{t.need || WORD[t.status]}</span>
                    </span>
                  </td>
                  <td className="mono">{t.pages || "–"}</td>
                  <td className="mono">{t.steps[1] > 0 ? `${t.steps[0]}/${t.steps[1]}` : "–"}</td>
                  <td className="mono" style={{ textAlign: "right" }}>{t.cost > 0 ? money(t.cost) : "–"}</td>
                  <td className="mono" style={{ textAlign: "right" }}>{when(t.updated)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}

/** Gehört der offene Vorschlag zu diesem Auftrag (oder zu seinem Auftraggeber, in dessen Vorschlag er zeichnet)? */
function proposalOwner(ai: AiSnapshot, t: AiTask | null): boolean {
  const p = ai.proposal;
  if (!p || !t) return false;
  return p.session === t.id || (t.parent != null && p.session === t.parent);
}
