// Mode menu of the AI column: the modes of a task and its cost limit.

import { Check } from "@phosphor-icons/react";
import { useState } from "react";
import type { AiMode } from "../../ipc";

export const MODES: { id: AiMode; label: string; desc: string; draws: boolean }[] = [
  { id: "fragen", label: "Fragen", desc: "Liest nur. Ändert nie etwas am Schema.", draws: false },
  { id: "planen", label: "Planen", desc: "Zeigt zuerst einen Plan. Gezeichnet wird erst nach „Ausführen“.", draws: false },
  { id: "freigabe", label: "Mit Freigabe", desc: "Zeichnet einen Vorschlag. Du übernimmst ihn selbst.", draws: true },
  { id: "automatisch", label: "Automatisch", desc: "Übernimmt selbst, wenn das Prüf-Tor bestanden ist. Sonst wartet er wie „Mit Freigabe“.", draws: true },
];

export const modeLabel = (m: AiMode) => MODES.find((x) => x.id === m)?.label ?? m;

/** Modes that can be chosen for this agent and the settings (order for Shift+Tab). */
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
