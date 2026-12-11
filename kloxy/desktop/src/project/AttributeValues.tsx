// The values of the company's attributes on one holder (the project, a plant, a room): one row each, saved when the
// field is left. Each value is one undo step with the project file.

import { useEffect, useState } from "react";
import { valueOptions, valuePlaceholder, type ValueRow } from "./attributes";
import { proj } from "./ipc";
import { afterChange, Note, Section } from "./projectUi";

export function AttributeValues({ holder, onMessage }: { holder: string; onMessage: (ok: boolean, message: string) => void }) {
  const [rows, setRows] = useState<ValueRow[]>([]);
  const [draft, setDraft] = useState<Record<string, string>>({});
  const load = async () => {
    const r = await proj.values(holder);
    setRows(r);
    setDraft(Object.fromEntries(r.map((x) => [x.attribute, x.text])));
  };
  useEffect(() => {
    void load().catch((e) => onMessage(false, String(e)));
  }, [holder]);

  const save = async (r: ValueRow, text: string) => {
    if (text === r.text) return;
    try {
      const out = await proj.valueSet(holder, r.attribute, text);
      await afterChange(out);
      onMessage(out.ok, out.message);
      await load();
    } catch (e) {
      onMessage(false, String(e));
    }
  };

  if (!rows.length) return null;
  return (
    <>
      <Section>Merkmale</Section>
      {rows.map((r) => {
        const options = valueOptions(r.value_type);
        const label = `${r.label}${r.required ? " *" : ""}`;
        return (
          <label key={r.attribute} className="sg-bld-row" title={r.type_label}>
            <span>{label}</span>
            {options ? (
              <select className="sg-input" value={draft[r.attribute] ?? ""} aria-label={r.label} onChange={(e) => void save(r, e.target.value)}>
                <option value="">–</option>
                {options.map((o) => (
                  <option key={o} value={o}>
                    {o}
                  </option>
                ))}
              </select>
            ) : (
              <input
                className="sg-input"
                value={draft[r.attribute] ?? ""}
                placeholder={valuePlaceholder(r.value_type)}
                aria-label={r.label}
                onChange={(e) => setDraft({ ...draft, [r.attribute]: e.target.value })}
                onBlur={(e) => void save(r, e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
              />
            )}
          </label>
        );
      })}
      {rows.some((r) => r.required && !r.text) && <Note>* verlangt die Firma</Note>}
    </>
  );
}
