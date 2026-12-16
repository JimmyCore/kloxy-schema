// Mode menu of the AI column: the modes of a task and its cost limit.

import { GearSix } from "@phosphor-icons/react";
import { ChoicePicker } from "../../design/ChoicePicker";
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
  return (
    <ChoicePicker label="Modus" value={modeLabel(mode)} className="ch-mode"
      items={MODES.filter(m => modes.includes(m.id)).map(m => ({
        id: m.id, label: m.label, hint: m.desc, selected: m.id === mode, pick: () => onMode(m.id),
      }))}
      footer={<div className="ac-limit">
        {locked && <small>Änderungen gelten ab der nächsten Nachricht.</small>}
        <label>Kostengrenze ($)
          <input className="sg-input" type="number" min={0} step={0.5}
            defaultValue={limit > 0 ? limit.toFixed(2) : ""} placeholder="Keine"
            aria-label="Kostengrenze in Dollar"
            onKeyDown={e => { if (e.key === "Enter") e.currentTarget.blur(); }}
            onBlur={e => {
              const next = Math.max(0, parseFloat(e.target.value) || 0);
              if (next !== limit) onLimit(next);
            }} />
        </label>
        <div><span>Bisher {cost.toFixed(2)} $</span>
          <button type="button" onClick={onSettings}><GearSix size={14} /> Einstellungen</button>
        </div>
      </div>} />
  );
}
