// One control per kind of value of the registry: checkbox, list box, number with unit, text, pattern with sample, path,
// list and record. The window draws every setting with these; what a setting is comes from its definition.

import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { ChoicePicker } from "../design/ChoicePicker";
import { Btn } from "../project/projectUi";
import type { SettingDef, SettingKind } from "./ipc";
import { pathRowText } from "./settingsLogic";
import { choiceValue, jsonText, listLines, numberChoices, numberText, parseJson, parseLines, parseNumber, patternProblem, patternSample, rangeText, valueSummary } from "./windowLogic";

/** What every control gets: the value shown, whether it can be changed, and how to hand a new value on. */
export interface ControlProps {
  def: SettingDef;
  value: unknown;
  disabled: boolean;
  onChange: (value: unknown) => void;
  /** a value typed but not taken over yet (`null`: none), for the sample next to the control */
  onDraft?: (value: unknown | null) => void;
  /** the label as drawn, with the hits of a search marked */
  label?: ReactNode;
}

type Of<T extends SettingKind["type"]> = Extract<SettingKind, { type: T }>;

/** A checkbox with its label to the right of the box; the row draws no label of its own. */
function SwitchControl({ def, value, disabled, onChange, label }: ControlProps) {
  return (
    <label className="st-check">
      <input type="checkbox" checked={value === true} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span>{label ?? def.label}</span>
    </label>
  );
}

function ChoiceControl({ def, kind, value, disabled, onChange }: ControlProps & { kind: Of<"choice"> }) {
  const code = String(value);
  return (
    <ChoicePicker className="st-choice" label={def.label} disabled={disabled} searchable={kind.options.length > 10}
      value={kind.options.find(o => o.value === code)?.label ?? code}
      items={kind.options.map(o => ({
        id: o.value, label: o.label, selected: code === o.value, pick: () => onChange(choiceValue(o.value, value)),
      }))} />
  );
}

/** A field that takes its text over on Enter and on leaving, and goes back on Escape. */
function useDraft(value: string, commit: (text: string) => boolean) {
  const [draft, setDraft] = useState<string | null>(null);
  useEffect(() => setDraft(null), [value]);
  const text = draft ?? value;
  const done = () => {
    if (draft !== null && commit(draft)) setDraft(null);
  };
  return {
    text,
    setDraft,
    props: {
      value: text,
      onChange: (e: { target: { value: string } }) => setDraft(e.target.value),
      onBlur: done,
      onKeyDown: (e: React.KeyboardEvent) => {
        if (e.key === "Enter") done();
        if (e.key === "Escape" && draft !== null) {
          e.stopPropagation();
          setDraft(null);
        }
      },
    },
  };
}

function NumberControl({ def, kind, value, disabled, onChange, onDraft }: ControlProps & { kind: Of<"number"> }) {
  const errorId = useId();
  const presets = numberChoices(kind, "");
  const [why, setWhy] = useState("");
  useEffect(() => setWhy(""), [value]);
  const apply = (raw: string) => {
    const p = parseNumber(raw, kind, def.unit);
    setWhy(p.ok ? "" : p.why);
    onDraft?.(null);
    if (p.ok && p.value !== value) onChange(p.value);
    return p.ok;
  };
  const field = useDraft(numberText(value, kind), apply);
  return (
    <div className="st-number">
      <div className={`sg-input st-number-box${why ? " is-error" : ""}`} aria-disabled={disabled}>
        <input className="st-num" inputMode="decimal" disabled={disabled} aria-label={def.label}
          aria-invalid={!!why} aria-describedby={why ? errorId : undefined} placeholder={kind.automatic?.label}
          title={why || rangeText(kind, def.unit)} {...field.props}
          onKeyDown={e => {
            field.props.onKeyDown(e);
            if (e.key === "Escape") { setWhy(""); onDraft?.(null); }
            if (e.key === "ArrowDown" && presets.length) {
              e.preventDefault();
              e.currentTarget.parentElement?.querySelector("button")?.click();
            }
          }}
          onChange={e => {
            field.setDraft(e.target.value);
            setWhy("");
            const typed = parseNumber(e.target.value, kind, def.unit);
            onDraft?.(typed.ok ? typed.value : null);
          }} />
        {def.unit && <span className="sg-unit">{def.unit}</span>}
        {presets.length > 0 && (
          <ChoicePicker iconOnly label={def.unit ? def.label + " · " + def.unit : def.label} value={field.text || kind.automatic?.label || ""} disabled={disabled}
            items={presets.map(label => {
              const parsed = parseNumber(label, kind, def.unit);
              return { id: label, label, selected: parsed.ok && parsed.value === value, pick: () => {
                if (apply(label)) field.setDraft(null);
              } };
            })} />
        )}
      </div>
      {why && <span id={errorId} className="st-why" role="alert">{why}</span>}
    </div>
  );
}

function TextControl({ def, value, disabled, onChange }: ControlProps) {
  const current = typeof value === "string" ? value : "";
  const field = useDraft(current, (t) => {
    if (t.trim() !== current) onChange(t.trim());
    return true;
  });
  return <input className="sg-input st-text" disabled={disabled} aria-label={def.label} {...field.props} />;
}

function PatternControl({ def, kind, value, disabled, onChange }: ControlProps & { kind: Of<"pattern"> }) {
  const current = typeof value === "string" ? value : "";
  const field = useDraft(current, (t) => {
    if (patternProblem(t.trim(), kind.placeholders)) return false;
    if (t.trim() !== current) onChange(t.trim());
    return true;
  });
  const tokens = kind.placeholders.map((p) => `${p.token} ${p.label}`).join(", ");
  const problem = patternProblem(field.text.trim(), kind.placeholders);
  return (
    <div className="st-inline">
      <input className={`sg-input sg-mono${problem ? " is-error" : ""}`} disabled={disabled} aria-label={def.label} aria-invalid={!!problem} title={problem || tokens} {...field.props} />
      <span className="st-sample sg-mono" title={`Beispiel: ${patternSample(field.text, kind.placeholders)}`}>
        {problem ? "" : patternSample(field.text, kind.placeholders)}
      </span>
    </div>
  );
}

function PathControl({ def, kind, value, disabled, onChange }: ControlProps & { kind: Of<"path"> }) {
  const path = typeof value === "string" ? value : "";
  const row = pathRowText(def.missing ? [path] : [], path, def.effective ?? "");
  const pick = async () => {
    const chosen = await open({ directory: kind.folder, multiple: false, title: def.label, defaultPath: path || undefined });
    if (chosen && !Array.isArray(chosen)) onChange(chosen);
  };
  return (
    <div className="st-inline">
      <div className={`sg-input is-readonly sg-mono st-path${path ? "" : " is-empty"}${row.gone ? " is-gone" : ""}`} title={row.title}>
        {row.text}
      </div>
      <Btn disabled={disabled} onClick={() => void pick()} title={kind.folder ? "Ordner wählen" : "Datei wählen"}>
        …
      </Btn>
    </div>
  );
}

/** A box next to the control, under the button that opened it: it does not move anything in the list. */
function Popover({ anchor, onClose, children }: { anchor: HTMLElement | null; onClose: () => void; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);
  useEffect(() => {
    if (!anchor) return;
    const r = anchor.getBoundingClientRect();
    const h = box.current?.offsetHeight ?? 260;
    setAt({ left: Math.max(8, Math.min(r.right - 420, window.innerWidth - 428)), top: r.bottom + h + 8 > window.innerHeight ? Math.max(8, r.top - h - 4) : r.bottom + 4 });
  }, [anchor]);
  return (
    <div ref={box} className="st-pop" role="group" style={{ left: at?.left ?? 0, top: at?.top ?? 0, visibility: at ? "visible" : "hidden" }} onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), onClose())}>
      {children}
    </div>
  );
}

/** Text of a list or a record in a box with a button "Übernehmen": the core checks it, a reason stays in the box. */
function EditBox({ def, text, hint, disabled, parse, onApply }: { def: SettingDef; text: string; hint: string; disabled: boolean; parse: (t: string) => { ok: true; value: unknown } | { ok: false; why: string }; onApply: (v: unknown) => void }) {
  const [openBox, setOpenBox] = useState(false);
  const [draft, setDraft] = useState(text);
  const [why, setWhy] = useState("");
  const button = useRef<HTMLButtonElement>(null);
  const apply = () => {
    const p = parse(draft);
    if (!p.ok) return setWhy(p.why);
    setOpenBox(false);
    onApply(p.value);
  };
  return (
    <>
      <button
        ref={button}
        type="button"
        className="sg-btn sg-btn--secondary"
        disabled={disabled}
        onClick={() => {
          setDraft(text);
          setWhy("");
          setOpenBox(true);
        }}
      >
        Bearbeiten …
      </button>
      {openBox && (
        <Popover anchor={button.current} onClose={() => setOpenBox(false)}>
          <div className="st-pop-head">{def.label}</div>
          <textarea className="sg-input sg-mono st-pop-text" value={draft} aria-label={def.label} spellCheck={false} autoFocus onChange={(e) => (setDraft(e.target.value), setWhy(""))} onKeyDown={(e) => e.key === "Enter" && e.ctrlKey && apply()} />
          <div className={`st-pop-hint${why ? " is-error" : ""}`}>{why || hint}</div>
          <div className="st-pop-foot">
            <Btn onClick={() => setOpenBox(false)}>Abbrechen</Btn>
            <Btn primary onClick={apply}>
              OK
            </Btn>
          </div>
        </Popover>
      )}
    </>
  );
}

function ListControl({ def, value, disabled, onChange }: ControlProps) {
  const items = listLines(value);
  return (
    <div className="st-inline">
      <EditBox def={def} text={items.join("\n")} hint="Ein Eintrag je Zeile" disabled={disabled} parse={(t) => ({ ok: true, value: parseLines(t) })} onApply={onChange} />
      <span className="st-summary" title={items.join(", ")}>
        {items.length ? items.join(", ") : valueSummary(items)}
      </span>
    </div>
  );
}

/** The window an editor of the record opens instead of the box. */
export interface RecordEditor {
  label: string;
  open: () => void;
}

function RecordControl({ def, value, disabled, onChange, editor }: ControlProps & { editor?: RecordEditor }) {
  return (
    <div className="st-inline">
      {editor ? (
        <Btn onClick={editor.open}>{editor.label}</Btn>
      ) : (
        <EditBox def={def} text={jsonText(value)} hint="Als JSON, der Kern prüft den Wert" disabled={disabled} parse={parseJson} onApply={onChange} />
      )}
      <span className="st-summary">{valueSummary(value)}</span>
    </div>
  );
}

/** The control of the kind of the setting; a record may bring an editor of its own. */
export function ValueControl({ editor, ...p }: ControlProps & { editor?: RecordEditor }) {
  const k = p.def.kind;
  switch (k.type) {
    case "switch":
      return <SwitchControl {...p} />;
    case "choice":
      return <ChoiceControl {...p} kind={k} />;
    case "number":
      return <NumberControl {...p} kind={k} />;
    case "text":
      return <TextControl {...p} />;
    case "pattern":
      return <PatternControl {...p} kind={k} />;
    case "path":
      return <PathControl {...p} kind={k} />;
    case "list":
      return <ListControl {...p} />;
    case "record":
      return <RecordControl {...p} editor={editor} />;
  }
}
