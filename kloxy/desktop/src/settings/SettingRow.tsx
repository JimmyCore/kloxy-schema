// One row of the settings window: the label in a fixed column (a checkbox carries its own) with an info button when the
// setting has help, the control of its kind, and at the end the lock and the reset to the level above. The help opens
// under the row on demand; a staged change colours the label.

import { ArrowCounterClockwise, Info, Lock, LockOpen } from "@phosphor-icons/react";
import { useId, useState, type ReactNode } from "react";
import { sampleDrawing } from "./effectLogic";
import type { SettingDef, SettingScope } from "./ipc";
import { recordEditor } from "./plugins";
import { GridPreview, SampleDrawing } from "./SampleDrawing";
import { ValueControl } from "./valueControls";
import { canLock, marks, usefulHelp, valueText, type Shown, type Who } from "./windowLogic";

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

/** The small info button after a label: toggles the help line, shows it as tooltip too. */
export function InfoButton({ label, help, open, controls, onToggle }: { label: string; help: string; open: boolean; controls: string; onToggle: () => void }) {
  return (
    <button type="button" className={`st-info${open ? " is-on" : ""}`} aria-expanded={open} aria-controls={controls} aria-label={`Hilfe: ${label}`} title={help} onClick={onToggle}>
      <Info size={16} />
    </button>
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
  const [helpOpen, setHelpOpen] = useState(false);
  const helpId = useId();
  const scheme = other("ui.scheme");
  const fixedTheme = def.key === "ui.theme_mode" && (scheme === "material" || scheme === "dracula");
  const sample = def.preview && def.preview !== "grid" ? sampleDrawing(def, draft ?? s.value, other) : null;
  const lockable = canLock(def, scope, who);
  const editor = def.kind.type === "record" ? recordEditor(def.kind.name) : undefined;
  const check = def.kind.type === "switch";
  const help = usefulHelp(def.label, def.help);
  // a search that finds the setting by its help shows the help
  const helpHit = !!query.trim() && !!help && marks(help, query).some((m) => m.hit) && !marks(def.label, query).some((m) => m.hit);
  const showHelp = !!help && (helpOpen || helpHit);
  const info = help ? <InfoButton label={def.label} help={help} open={showHelp} controls={helpId} onToggle={() => setHelpOpen(!showHelp)} /> : null;
  const label: ReactNode = <><Marked text={def.label} query={query} />{scope === "project" && def.profile && !staged && <small> · {def.profile}</small>}</>;
  const above = scope === "project" ? "Firmenwert" : "Standardwert";
  const reset = s.deviates && can.ok && !fixedTheme;
  const cls = `st-row${check ? " is-check" : ""}${staged ? " is-staged" : ""}${hit ? " is-hit" : ""}${can.ok ? "" : " is-off"}`;
  return (
    <div className={cls} id={rowDomId(def.key)} data-key={def.key} title={can.why || undefined}>
      {def.key === "sheet.grid" && <GridPreview spacing={draft ?? s.value} style={other("sheet.grid_style")} />}
      {!check && (
        <div className="st-label">
          <span className="st-label-text">{label}</span>
          {info}
        </div>
      )}
      <div className="st-control">
        {def.key === "ui.accent" && def.kind.type === "choice" ? (
          <div className="st-accents" role="group" aria-label={def.label}>
            {def.kind.options.map((option) => (
              <button type="button" key={option.value} data-swatch={option.value} title={option.label} aria-label={option.label}
                aria-pressed={option.value === s.value} disabled={!can.ok} onClick={() => onChange(option.value)}>
                {option.value === "scheme" && "Auto"}
              </button>
            ))}
          </div>
        ) : fixedTheme ? (
          <span className="sg-muted">{scheme === "material" ? "Hell · Material Light" : "Dunkel · Dracula"}</span>
        ) : (
          <ValueControl def={def} value={s.value} disabled={!can.ok} editor={editor} label={label} onChange={onChange} onDraft={setDraft} />
        )}
        {check && info}
        {sample && <SampleDrawing drawing={sample} label={`Beispiel: ${def.label}`} />}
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
      {showHelp && (
        <div className="st-help" id={helpId}>
          <Marked text={help} query={query} />
        </div>
      )}
    </div>
  );
}
