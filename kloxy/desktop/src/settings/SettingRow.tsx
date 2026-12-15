// One row of the settings window: label, the control of its kind, where the value comes from, lock and reset.
// The row has the same height and the same columns for every kind of value, so nothing moves when the list changes.

import { ArrowCounterClockwise, Lock, LockOpen } from "@phosphor-icons/react";
import { useState } from "react";
import { sampleDrawing } from "./effectLogic";
import type { SettingDef, SettingScope } from "./ipc";
import { recordEditor } from "./plugins";
import { SampleDrawing } from "./SampleDrawing";
import { ValueControl } from "./valueControls";
import { canLock, editable, ORIGIN_LABEL, shown, type Who } from "./windowLogic";

export const rowDomId = (key: string): string => `st-${key.replace(/\W/g, "-")}`;

interface Props {
  def: SettingDef;
  scope: SettingScope;
  who: Who;
  /** the row a deep link or a search hit points at */
  hit: boolean;
  /** the value that applies for another setting, for the sample of a drawing that needs two */
  other: (key: string) => unknown;
  onChange: (value: unknown) => void;
  onReset: () => void;
  onLock: (on: boolean) => void;
}

const effectNote = { view: "", new_work: "", existing_sheets: "\nBetrifft schon vorhandene Blätter" };

export function SettingRow({ def, scope, who, hit, other, onChange, onReset, onLock }: Props) {
  const s = shown(def, scope);
  const [draft, setDraft] = useState<unknown>(null);
  const sample = def.preview ? sampleDrawing(def, draft ?? s.value, other) : null;
  const can = editable(def, scope, who);
  const lockable = canLock(def, scope, who);
  const editor = def.kind.type === "record" ? recordEditor(def.kind.name) : undefined;
  return (
    <div className={`st-row${hit ? " is-hit" : ""}`} id={rowDomId(def.key)} data-key={def.key}>
      <div className="st-label" title={`${def.help}${effectNote[def.effect]}\n${def.key}`}>
        {def.label}
      </div>
      <div className={`st-control${can.ok ? "" : " is-off"}`} title={can.why || undefined}>
        <ValueControl def={def} value={s.value} disabled={!can.ok} editor={editor} onChange={onChange} onDraft={setDraft} />
        {sample && <SampleDrawing drawing={sample} label={`Beispiel: ${def.label}`} />}
      </div>
      <div className={`st-origin${s.origin === "default" ? "" : " is-set"}`} title={`Wert aus: ${ORIGIN_LABEL[s.origin]}`}>
        {ORIGIN_LABEL[s.origin]}
      </div>
      <div className="st-acts">
        {lockable ? (
          <button type="button" className={`sg-btn sg-btn--icon${s.locked ? " is-on" : ""}`} aria-pressed={s.locked} aria-label={`${def.label}: für die Projekte festlegen`} title={s.locked ? "Für die Projekte festgelegt, Klick gibt frei" : "Für die Projekte festlegen"} onClick={() => onLock(!s.locked)}>
            {s.locked ? <Lock size={14} /> : <LockOpen size={14} />}
          </button>
        ) : (
          s.locked && (
            <span className="st-lock" title="Von der Firma festgelegt">
              <Lock size={14} />
            </span>
          )
        )}
        <button type="button" className={`sg-btn sg-btn--icon st-reset${s.deviates && can.ok ? "" : " is-hidden"}`} disabled={!s.deviates || !can.ok} tabIndex={s.deviates && can.ok ? 0 : -1} aria-label={`${def.label}: auf den Wert der Ebene darüber zurücksetzen`} title="Zurücksetzen" onClick={onReset}>
          <ArrowCounterClockwise size={14} />
        </button>
      </div>
    </div>
  );
}
