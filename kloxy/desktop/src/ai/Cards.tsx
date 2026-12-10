// Building blocks of the AI column: pinned plan, foldable tool steps and the cards (question, plan to approve, cost
// limit). State by shape and text, no colour dots; fixed heights where something folds.

import { CaretDown, CaretRight, Check, Warning } from "@phosphor-icons/react";
import { useState } from "react";
import type { AiAnswer, AiCard, AiItem, AiSession, AiTask } from "../ipc";

export function PlanBar({ plan }: { plan: AiSession["plan"] }) {
  const [open, setOpen] = useState(false);
  const done = plan.filter((p) => p.done).length;
  const pages = [...new Set(plan.map((p) => p.page).filter((p): p is number => p !== null))];
  return (
    <div className="ch-plan">
      <button type="button" className="ch-plan-head" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className="b">Plan {done} von {plan.length}</span>
        {pages.length > 0 && <span className="sg-muted">Blatt {pages.join(", ")}</span>}
        <span style={{ flex: 1 }} />
        {open ? <CaretDown size={10} weight="bold" aria-hidden="true" /> : <CaretRight size={10} weight="bold" aria-hidden="true" />}
      </button>
      {open && <PlanSteps plan={plan} />}
    </div>
  );
}

function PlanSteps({ plan }: { plan: AiSession["plan"] }) {
  return (
    <ol className="ch-steps">
      {plan.map((p, i) => (
        <li key={i} className={p.done ? "is-done" : undefined}>
          <span className="box" aria-label={p.done ? "erledigt" : "offen"}>{p.done ? "✓" : ""}</span>
          <span className="t">{p.text}</span>
          {p.page !== null && <span className="pg">Bl. {p.page}</span>}
        </li>
      ))}
    </ol>
  );
}

/** Steps of an answer: folded it is one line; warnings are always open. */
export function StepItems({ items }: { items: AiItem[] }) {
  const [open, setOpen] = useState(false);
  const warns = items.filter((i) => i.warn);
  const ok = items.filter((i) => !i.warn);
  // few steps without a warning: show them directly, nothing to save there
  const fold = ok.length > 2;
  const shown = fold && !open ? [] : ok;
  const sum = ok.slice(0, 2).map((i) => i.text).join(", ");
  return (
    <div className="ch-items">
      {fold && (
        <button type="button" className="ch-fold" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? <CaretDown size={10} weight="bold" aria-hidden="true" /> : <CaretRight size={10} weight="bold" aria-hidden="true" />}
          <span className="t">{ok.length} Schritte{!open && sum ? `: ${sum}${ok.length > 2 ? " …" : ""}` : ""}</span>
        </button>
      )}
      {[...shown, ...warns].map((it, k) => (
        <div key={k} className={`ch-item${it.warn ? " is-warn" : ""}`}>
          {it.warn ? <Warning size={12} aria-label="Warnung" /> : <Check size={12} aria-hidden="true" />}
          <span>{it.text}</span>
        </div>
      ))}
    </div>
  );
}

const STATE_WORD: Record<string, string> = { bereit: "bereit", arbeitet: "läuft", wartet: "wartet", fertig: "fertig", unterbrochen: "unterbrochen" };
const STATE_GLYPH: Record<string, string> = { bereit: "·", arbeitet: "⟳", wartet: "◧", fertig: "✓", unterbrochen: "‖" };

/** Sub-tasks of a task as indented rows; a click opens the history of the sub-task. */
export function SubTaskRows({ tasks, agentName, onOpen }: { tasks: AiTask[]; agentName: (id: number) => string; onOpen: (t: AiTask) => void }) {
  if (tasks.length === 0) return null;
  return (
    <div className="ch-subs" role="list" aria-label="Unteraufträge">
      {tasks.map((t) => (
        <button key={t.id} type="button" role="listitem" className="ch-sub" title={`${t.title}
Klick: Verlauf öffnen`} onClick={() => onOpen(t)}>
          <span className="tl-st" aria-hidden="true">{STATE_GLYPH[t.status] ?? "·"}</span>
          <span className="a">{agentName(t.agent)}</span>
          <span className="sg-muted s">Unterauftrag: {t.need || STATE_WORD[t.status] || t.status}{t.cost > 0 ? `, ${t.cost.toFixed(2)} $` : ""}</span>
          <CaretRight size={10} weight="bold" aria-hidden="true" />
        </button>
      ))}
    </div>
  );
}

export function CardView({ card, plan, busy, onAnswer, onWrite }: { card: AiCard; plan: AiSession["plan"]; busy: boolean; onAnswer: (a: AiAnswer) => void; onWrite: (hint: string) => void }) {
  const [picked, setPicked] = useState<string[]>([]);
  if (card.kind === "children") {
    return (
      <div className="sg-card-ask" role="group" aria-label="Wartet auf Unteraufträge">
        <div className="head">Wartet auf {card.children.length === 1 ? "einen Unterauftrag" : `${card.children.length} Unteraufträge`}</div>
        <div className="q sg-muted">Sie arbeiten gleichzeitig und schreiben in diesen Vorschlag. Danach macht der Auftrag mit ihren Berichten weiter.</div>
        <div className="acts">
          <button type="button" className="sg-btn" onClick={() => onAnswer({ action: "stop" })}>Alle anhalten</button>
        </div>
      </div>
    );
  }
  if (card.kind === "lock") {
    return (
      <div className="sg-card-ask" role="group" aria-label="Wartet auf Schreibrecht">
        <div className="head">Wartet auf Schreibrecht</div>
        <div className="q">Der Vorschlag von {card.owner} ist noch offen. Sobald er übernommen oder verworfen ist, zeichnet dieser Auftrag weiter.</div>
        <div className="acts">
          <button type="button" className="sg-btn" onClick={() => onAnswer({ action: "stop" })}>Nicht warten</button>
        </div>
      </div>
    );
  }
  if (card.kind === "question") {
    return (
      <div className="sg-card-ask" role="group" aria-label="Rückfrage">
        <div className="head">Rückfrage</div>
        <div className="q">{card.question}</div>
        <div className="acts">
          {card.options.map((o) =>
            card.multi ? (
              <button key={o} type="button" className={`sg-btn${picked.includes(o) ? " is-on" : ""}`} aria-pressed={picked.includes(o)} disabled={busy} onClick={() => setPicked(picked.includes(o) ? picked.filter((x) => x !== o) : [...picked, o])}>{o}</button>
            ) : (
              <button key={o} type="button" className="sg-btn" disabled={busy} onClick={() => onAnswer({ action: "reply", text: o })}>{o}</button>
            ),
          )}
          {card.multi && card.options.length > 0 && (
            <button type="button" className="sg-btn sg-btn--primary" disabled={busy || picked.length === 0} onClick={() => onAnswer({ action: "reply", text: picked.join(", ") })}>Antworten</button>
          )}
          <button type="button" className="sg-btn" disabled={busy} onClick={() => onWrite("Eigene Antwort …")}>Eigene Antwort …</button>
        </div>
      </div>
    );
  }
  if (card.kind === "plan") {
    const pages = new Set(plan.map((p) => p.page).filter((p) => p !== null)).size;
    return (
      <div className="sg-card-ask" role="group" aria-label="Plan zur Freigabe">
        <div className="head">Plan zur Freigabe{pages > 1 ? `, ${pages} Blätter` : ""}</div>
        <PlanSteps plan={plan} />
        <div className="acts">
          <button type="button" className="sg-btn sg-btn--primary" disabled={busy} onClick={() => onAnswer({ action: "run" })}>Ausführen</button>
          <button type="button" className="sg-btn" disabled={busy} onClick={() => onWrite("Was soll am Plan anders werden?")}>Ändern …</button>
          <button type="button" className="sg-btn" disabled={busy} onClick={() => onAnswer({ action: "discard" })}>Verwerfen</button>
        </div>
      </div>
    );
  }
  return (
    <div className="sg-card-ask" role="group" aria-label={card.day ? "Tagesgrenze" : "Kostengrenze"}>
      <div className="head">{card.day ? "Tagesgrenze erreicht" : "Kostengrenze erreicht"}</div>
      <div className="q">{card.day ? `Alle Aufträge zusammen haben heute die Grenze von ${card.limit.toFixed(2)} $ erreicht.` : `Der Auftrag hat die Grenze von ${card.limit.toFixed(2)} $ erreicht.`}</div>
      <div className="acts">
        <button type="button" className="sg-btn sg-btn--primary" disabled={busy} onClick={() => onAnswer({ action: "continue" })}>{card.day ? "Heute weiter" : "Weiter"} bis {(card.limit * 2).toFixed(2)} $</button>
        <button type="button" className="sg-btn" disabled={busy} onClick={() => onAnswer({ action: "stop" })}>Anhalten</button>
      </div>
    </div>
  );
}
