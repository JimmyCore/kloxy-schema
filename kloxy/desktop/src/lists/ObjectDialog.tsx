// The properties of one project article or data point: every field, set like a cell of its list (one undo step each).

import { useEffect, useState } from "react";
import { proj, type ObjectForm } from "../project/ipc";
import { afterChange, Btn, Win } from "../project/projectUi";
import { choiceValues, fieldCell } from "./objectForm";

export function ObjectDialog({ object, onClose, onChanged }: { object: string; onClose: () => void; onChanged: () => Promise<void> }) {
  const [form, setForm] = useState<ObjectForm | null>(null);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const load = async () => {
    try {
      setForm(await proj.objectForm(object));
    } catch (e) {
      setErr(String(e));
    }
  };
  useEffect(() => void load(), [object]);

  const set = async (i: number, value: string) => {
    const f = form?.fields[i];
    const cell = f && fieldCell(object, f, value);
    if (!cell) return;
    setBusy(true);
    setErr("");
    try {
      const r = await proj.listSetCells([cell], false);
      if (r.refused.length) setErr(r.refused[0].reason);
      await afterChange(r);
      await onChanged();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
      await load();
    }
  };

  return (
    <Win title={form?.title ?? "Eigenschaften"} width={460} error={err} onClose={onClose} footer={<Btn onClick={onClose}>Schliessen</Btn>}>
      {form?.fields.map((f, i) => (
        <div key={f.field} className="sg-field">
          <label>{f.label}</label>
          {f.choices.length ? (
            <select disabled={busy} value={f.value} onChange={(e) => void set(i, e.target.value)}>
              {choiceValues(f).map((c) => (
                <option key={c} value={c}>
                  {c || "–"}
                </option>
              ))}
            </select>
          ) : (
            <input
              key={`${f.field}:${f.value}`}
              disabled={busy}
              defaultValue={f.value}
              onBlur={(e) => void set(i, e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") void set(i, e.currentTarget.value);
              }}
            />
          )}
        </div>
      ))}
    </Win>
  );
}
