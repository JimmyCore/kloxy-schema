// The question before a setting changes sheets that exist: what it touches, a short list to look at, and what to do with
// the sheets. A fixed box over the window, so nothing in the list moves.

import { Btn } from "../project/projectUi";
import type { EffectPreview, Existing } from "./ipc";
import { EFFECT_ACTIONS, effectRows, headline, sheetList, type EffectRow } from "./effectLogic";

interface Props {
  /** the name of the setting */
  label: string;
  effect: EffectPreview;
  busy: boolean;
  /** why the last answer failed; empty when it did not */
  error: string;
  onChoose: (existing: Existing) => void;
  onCancel: () => void;
  onJump: (to: NonNullable<EffectRow["jump"]>) => void;
}

export function EffectDialog({ label, effect, busy, error, onChoose, onCancel, onJump }: Props) {
  const { rows, more } = effectRows(effect);
  const keep = EFFECT_ACTIONS[0];
  const follow = EFFECT_ACTIONS[1];
  return (
    <div className="st-fx-scrim">
      <div className="st-fx" role="alertdialog" aria-label={label} onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), onCancel())}>
        <div className="st-fx-head" title={label}>
          {label}
        </div>
        <div className="st-fx-line">{headline(effect)}</div>
        <div className="st-fx-sheets" title={effect.sheets.join(", ")}>
          {effect.sheets.length ? `Blätter ${sheetList(effect.sheets)}` : ""}
        </div>
        <div className="st-fx-list" role="list" aria-label="Betroffen">
          {rows.map((r) => (
            <div key={r.key} role="listitem" className={`st-fx-row${r.jump ? " is-jump" : ""}`} title={r.jump ? "Im Blatt zeigen" : undefined} onClick={() => r.jump && onJump(r.jump)}>
              <span className="st-fx-text sg-mono">{r.text}</span>
              <span className="st-fx-sheet">{r.sheet}</span>
            </div>
          ))}
        </div>
        <div className={`st-fx-more${error ? " is-error" : ""}`} role={error ? "alert" : undefined} title={error || undefined}>
          {error || (more > 0 ? `und ${more} weitere` : "")}
        </div>
        <div className="st-fx-foot">
          <Btn onClick={onCancel} disabled={busy}>
            Abbrechen
          </Btn>
          <Btn onClick={() => onChoose(keep.existing)} disabled={busy} title={keep.title}>
            {keep.label}
          </Btn>
          <button type="button" className="sg-btn sg-btn--primary" autoFocus disabled={busy} title={follow.title} onClick={() => onChoose(follow.existing)}>
            {follow.label}
          </button>
        </div>
      </div>
    </div>
  );
}
