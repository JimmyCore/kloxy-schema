// Table of attributes (label, value, target in the title block) shared by the project data and company windows.

import type { Attribute, FieldChoice, Target } from "../ipc";
import { targetFrom, targetKey, type AttrRow } from "../projectLogic";
import { sameRect } from "../projectUi";

function TargetSelect({ row, fields, headers, onChange }: { row: AttrRow; fields: FieldChoice[]; headers: string[]; onChange: (t: Target) => void }) {
  const key = targetKey(row.a.target, fields, sameRect);
  return (
    <select className="sg-input" value={key} aria-label={`Ziel von ${row.a.label}`} onChange={(e) => onChange(targetFrom(e.target.value, row, fields))}>
      <option value="none">Nur im Projekt</option>
      {headers.map((h, i) => (
        <option key={h} value={`h${i}`}>{h}</option>
      ))}
      {key === "cur" && <option value="cur">{row.text || "Feld im Schriftfeld"}</option>}
      {fields.map((f, i) => (
        <option key={i} value={`f${i}`}>{f.describe}</option>
      ))}
    </select>
  );
}

export function AttrTable({ rows, fields, headers, onChange, onRemove }: { rows: AttrRow[]; fields: FieldChoice[]; headers: string[]; onChange: (i: number, a: Attribute) => void; onRemove: (i: number) => void }) {
  return (
    <table className="sg-table" style={{ tableLayout: "fixed" }}>
      <colgroup>
        <col style={{ width: 156 }} />
        <col />
        <col style={{ width: 230 }} />
        <col style={{ width: 48 }} />
      </colgroup>
      <thead>
        <tr><th style={{ paddingLeft: "var(--form-pad)" }}>Bezeichnung</th><th>Wert</th><th>Ziel im Schriftfeld</th><th /></tr>
      </thead>
      <tbody>
        {rows.map((r, i) => (
          <tr key={i}>
            <td style={{ paddingLeft: "var(--form-pad)" }}><input className="sg-input" value={r.a.label} aria-label="Bezeichnung" onChange={(e) => onChange(i, { ...r.a, label: e.target.value })} /></td>
            <td><input className="sg-input" value={r.a.value} aria-label={`Wert ${r.a.label}`} onChange={(e) => onChange(i, { ...r.a, value: e.target.value })} /></td>
            <td><TargetSelect row={r} fields={fields} headers={headers} onChange={(t) => onChange(i, { ...r.a, target: t })} /></td>
            <td style={{ paddingRight: "var(--form-pad)" }}><button type="button" className="sg-btn sg-btn--icon" title="Attribut entfernen" aria-label={`${r.a.label} entfernen`} onClick={() => onRemove(i)}>×</button></td>
          </tr>
        ))}
        {rows.length === 0 && <tr><td colSpan={4} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Keine Attribute.</td></tr>}
      </tbody>
    </table>
  );
}
