// One row of the settings window: the label in a fixed column (a checkbox carries its own), the control of its kind, the help
// under it, and at the end the lock and the reset to the level above. A staged change colours the label.

import { ArrowCounterClockwise, Lock, LockOpen } from "@phosphor-icons/react";
import { useState, type ReactNode } from "react";
import { sampleDrawing } from "./effectLogic";
import type { SettingDef, SettingScope } from "./ipc";
import { recordEditor } from "./plugins";
import { SampleDrawing } from "./SampleDrawing";
import { ValueControl } from "./valueControls";
import { canLock, marks, valueText, type Shown, type Who } from "./windowLogic";

export const rowDomId = (key: string): string => `st-${key.replace(/\W/g, "-")}`;

/** The text with the hits of the search marked. */
export function Marked({ text, query }: { text: string; query: string }) {
  if (!query.trim()) return <>{text}</>;
  return (
    <>
      {marks(text, query).map((m, i) =>
        m.hit ? (
          <mark key={i} className="st-mark">
            {m.text}
          </mark>
        ) : (
          m.text
        ),
      )}
    </>
  );
}

interface Props {
  def: SettingDef;
  scope: SettingScope;
  who: Who;
  /** the value as shown: the staged one over what is written */
  s: Shown;
  /** whether the value can be changed, and if not why */
  can: { ok: boolean; why: string };
  staged: boolean;
  /** the row a deep link points at */
  hit: boolean;
  query: string;
  /** the value that applies for another setting, for the sample of a drawing that needs two */
  other: (key: string) => unknown;
  onChange: (value: unknown) => void;
  onReset: () => void;
  onLock: (on: boolean) => void;
}

export function SettingRow({ def, scope, who, s, can, staged, hit, query, other, onChange, onReset, onLock }: Props) {
  const [draft, setDraft] = useState<unknown>(null);
  const sample = def.preview ? sampleDrawing(def, draft ?? s.value, other) : null;
  const lockable = canLock(def, scope, who);
  const editor = def.kind.type === "record" ? recordEditor(def.kind.name) : undefined;
  const check = def.kind.type === "switch";
  const label: ReactNode = <Marked text={def.label} query={query} />;
  const above = scope === "project" ? "Firmenwert" : "Standardwert";
  const reset = s.deviates && can.ok;
  const cls = `st-row${check ? " is-check" : ""}${staged ? " is-staged" : ""}${hit ? " is-hit" : ""}${can.ok ? "" : " is-off"}`;
  return (
    <div className={cls} id={rowDomId(def.key)} data-key={def.key} title={can.why || undefined}>
      {!check && <div className="st-label">{label}</div>}
      <div className="st-field">
        <div className="st-control">
          <ValueControl def={def} value={s.value} disabled={!can.ok} editor={editor} label={label} onChange={onChange} onDraft={setDraft} />
          {sample && <SampleDrawing drawing={sample} label={`Beispiel: ${def.label}`} />}
        </div>
        {def.help && (
          <div className="st-help">
            <Marked text={def.help} query={query} />
          </div>
        )}
      </div>
      <div className="st-acts">
        {lockable ? (
          <button type="button" className={`st-icon${s.locked ? " is-on" : ""}`} aria-pressed={s.locked} aria-label={`${def.label}: für die Projekte festlegen`} title={s.locked ? "Für die Projekte festgelegt, Klick gibt frei" : "Für die Projekte festlegen"} onClick={() => onLock(!s.locked)}>
            {s.locked ? <Lock size={14} /> : <LockOpen size={14} />}
          </button>
        ) : (
          s.locked && (
            <span className="st-icon is-static" title="Von der Firma festgelegt">
              <Lock size={14} />
            </span>
          )
        )}
        <button type="button" className={`st-icon st-reset${reset ? "" : " is-hidden"}`} disabled={!reset} tabIndex={reset ? 0 : -1} aria-label={`${def.label}: auf ${above} zurücksetzen`} title={`Auf ${above} zurücksetzen: ${valueText(def, s.inherited)}`} onClick={onReset}>
          <ArrowCounterClockwise size={14} />
        </button>
      </div>
    </div>
  );
}
