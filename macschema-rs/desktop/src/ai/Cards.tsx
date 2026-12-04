// Bausteine der KI-Spalte für K2 (docs/ki-agenten-konzept.md 3.3–3.5): angehefteter Plan, zuklappbare Werkzeugschritte,
// Karten (Rückfrage, Plan zur Freigabe, Kostengrenze), Modus-Menü und Vorschläge für „/“ und „@“.
// Zustand über Form und Text, keine Farbpunkte; feste Höhen dort, wo etwas auf- und zuklappt.

import { CaretDown, CaretRight, Check, Warning } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import type { AiAnswer, AiCard, AiItem, AiMode, AiSession, AiTask } from "../ipc";

// ---------------------------------------------------------------- Modus

export const MODES: { id: AiMode; label: string; desc: string; draws: boolean }[] = [
  { id: "fragen", label: "Fragen", desc: "Liest nur. Ändert nie etwas am Schema.", draws: false },
  { id: "planen", label: "Planen", desc: "Zeigt zuerst einen Plan. Gezeichnet wird erst nach „Ausführen“.", draws: false },
  { id: "freigabe", label: "Mit Freigabe", desc: "Zeichnet einen Vorschlag. Du übernimmst ihn selbst.", draws: true },
  { id: "automatisch", label: "Automatisch", desc: "Übernimmt selbst, wenn das Prüf-Tor bestanden ist. Sonst wartet er wie „Mit Freigabe“.", draws: true },
];

export const modeLabel = (m: AiMode) => MODES.find((x) => x.id === m)?.label ?? m;

/** Modi, die für diesen Agenten und die Einstellungen wählbar sind (Reihenfolge für Umschalt+Tab). */
export function modesFor(canDraw: boolean, allowAuto: boolean): AiMode[] {
  return MODES.filter((m) => (canDraw || !m.draws) && (allowAuto || m.id !== "automatisch")).map((m) => m.id);
}

export function ModeMenu({ mode, modes, limit, cost, locked, onMode, onLimit, onSettings }: { mode: AiMode; modes: AiMode[]; limit: number; cost: number; locked: boolean; onMode: (m: AiMode) => void; onLimit: (l: number) => void; onSettings: () => void }) {
  const [draft, setDraft] = useState(limit > 0 ? limit.toFixed(2) : "");
  return (
    <div className="sg-menu ch-menu" role="menu" onMouseDown={(e) => e.stopPropagation()}>
      <div className="sec">Modus für diesen Auftrag</div>
      {MODES.filter((m) => modes.includes(m.id)).map((m) => (
        <div key={m.id} role="menuitemradio" aria-checked={m.id === mode} className={`sg-mi${m.id === mode ? " is-checked" : ""}`} title={m.desc} onClick={() => onMode(m.id)}>
          {m.id === mode ? <Check size={16} /> : <span />}
          <div>{m.label}</div>
          <span />
        </div>
      ))}
      {locked && <div className="sec">Der Agent arbeitet: der neue Modus gilt ab der nächsten Nachricht.</div>}
      <div className="sep" />
      <div className="sec">Kostengrenze</div>
      <div className="ch-limit">
        <input
          className="sg-input"
          type="number"
          min={0}
          step={0.5}
          value={draft}
          placeholder="keine"
          aria-label="Kostengrenze in Dollar"
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && onLimit(Math.max(0, parseFloat(draft) || 0))}
          onBlur={() => onLimit(Math.max(0, parseFloat(draft) || 0))}
        />
        <span className="sg-muted">$, bisher {cost.toFixed(2)} $</span>
      </div>
      <div className="sep" />
      <div role="menuitem" className="sg-mi" onClick={onSettings}>
        <span />
        <div>Einstellungen › KI …</div>
        <span />
      </div>
      <div className="sec">Umschalten: Umschalt+Tab in der Eingabe</div>
    </div>
  );
}

// ---------------------------------------------------------------- Plan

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

// ---------------------------------------------------------------- Werkzeugschritte

/** Schritte einer Antwort: zugeklappt eine Zeile; Warnungen stehen immer offen da. */
export function StepItems({ items }: { items: AiItem[] }) {
  const [open, setOpen] = useState(false);
  const warns = items.filter((i) => i.warn);
  const ok = items.filter((i) => !i.warn);
  // wenige Schritte ohne Warnung: direkt zeigen, da gibt es nichts zu sparen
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

// ---------------------------------------------------------------- Karten

const STATE_WORD: Record<string, string> = { bereit: "bereit", arbeitet: "läuft", wartet: "wartet", fertig: "fertig", unterbrochen: "unterbrochen" };
const STATE_GLYPH: Record<string, string> = { bereit: "·", arbeitet: "⟳", wartet: "◧", fertig: "✓", unterbrochen: "‖" };

/** Unteraufträge eines Auftrags als eingerückte Zeilen; Klick öffnet den Verlauf des Unterauftrags. */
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

// ---------------------------------------------------------------- „/“ und „@“

export interface Suggestion {
  key: string;
  label: string;
  hint: string;
  /** ersetzt das angefangene Wort */
  insert: string;
}

export const SLASH: { cmd: string; hint: string }[] = [
  { cmd: "/neu", hint: "Neuer Auftrag für diesen Agenten" },
  { cmd: "/aufträge", hint: "Liste der Aufträge" },
  { cmd: "/fragen", hint: "Modus Fragen" },
  { cmd: "/planen", hint: "Modus Planen" },
  { cmd: "/freigabe", hint: "Modus Mit Freigabe" },
  { cmd: "/automatisch", hint: "Modus Automatisch" },
  { cmd: "/kosten", hint: "Kosten und Grenze anzeigen" },
];

/** Vorschläge für das Wort vor dem Cursor: „/“ am Anfang = Befehle, „@“ = Blätter. */
export function suggestionsFor(text: string, caret: number, pages: { num: number; title: string }[]): { from: number; items: Suggestion[] } | null {
  const before = text.slice(0, caret);
  const m = /(^|\s)([/@])([^\s]*)$/u.exec(before);
  if (!m) return null;
  const from = before.length - m[2].length - m[3].length;
  const q = m[3].toLowerCase();
  if (m[2] === "/") {
    if (from !== 0) return null;
    const items = SLASH.filter((c) => c.cmd.slice(1).startsWith(q)).map((c) => ({ key: c.cmd, label: c.cmd, hint: c.hint, insert: c.cmd }));
    return items.length ? { from, items } : null;
  }
  const items = pages
    .filter((p) => !q || String(p.num).startsWith(q) || p.title.toLowerCase().includes(q))
    .slice(0, 8)
    .map((p) => ({ key: `p${p.num}`, label: `Blatt ${p.num}`, hint: p.title, insert: `Blatt ${p.num} ` }));
  return items.length ? { from, items } : null;
}

export function SuggestList({ items, active, onPick }: { items: Suggestion[]; active: number; onPick: (s: Suggestion) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    ref.current?.querySelector(".is-checked")?.scrollIntoView({ block: "nearest" });
  }, [active]);
  return (
    <div ref={ref} className="sg-menu ch-menu ch-suggest" role="listbox" onMouseDown={(e) => e.preventDefault()}>
      {items.map((s, i) => (
        <div key={s.key} role="option" aria-selected={i === active} className={`sg-mi${i === active ? " is-checked" : ""}`} onClick={() => onPick(s)}>
          <span />
          <div>
            {s.label}
            <small>{s.hint}</small>
          </div>
          <span />
        </div>
      ))}
    </div>
  );
}
