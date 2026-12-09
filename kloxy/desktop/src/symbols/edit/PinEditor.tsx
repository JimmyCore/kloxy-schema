import { useState } from "react";
import type { Pin } from "../../catalog/ipc";
import { Btn } from "../../project/projectUi";
import { toNum } from "../../shell/form";
import { nextPin, patchPin } from "../symbolEditLogic";

/** Pins of a symbol: name and position relative to the insertion point. */
export function PinEditor({ pins, onChange }: { pins: Pin[]; onChange: (p: Pin[]) => void }) {
  const set = (i: number, patch: Partial<Pin>) => onChange(patchPin(pins, i, patch));
  const [text, setText] = useState<Record<string, string>>({});
  const numField = (i: number, key: "x" | "y") => {
    const k = `${i}${key}`;
    return (
      <input
        className="sg-input sg-mono"
        value={text[k] ?? String(pins[i][key])}
        inputMode="decimal"
        aria-label={`Anschluss ${i + 1} ${key.toUpperCase()}`}
        onChange={(e) => {
          setText({ ...text, [k]: e.target.value });
          const n = toNum(e.target.value);
          if (n !== null) set(i, { [key]: n });
        }}
        onBlur={() => setText((t) => Object.fromEntries(Object.entries(t).filter(([kk]) => kk !== k)))}
      />
    );
  };
  return (
    <div>
      <table className="sg-table" style={{ tableLayout: "fixed" }}>
        <colgroup><col style={{ width: 28 }} /><col /><col style={{ width: 72 }} /><col style={{ width: 72 }} /><col style={{ width: 32 }} /></colgroup>
        <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>#</th><th>Name</th><th>x</th><th>y</th><th /></tr></thead>
        <tbody>
          {pins.map((p, i) => (
            <tr key={i}>
              <td className="mono sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>{i + 1}</td>
              <td><input className="sg-input" value={p.name} aria-label={`Anschluss ${i + 1} Name`} onChange={(e) => set(i, { name: e.target.value })} /></td>
              <td>{numField(i, "x")}</td>
              <td>{numField(i, "y")}</td>
              <td><button type="button" className="sg-btn sg-btn--icon" title="Anschluss entfernen" aria-label={`Anschluss ${i + 1} entfernen`} onClick={() => onChange(pins.filter((_, k) => k !== i))}>×</button></td>
            </tr>
          ))}
          {pins.length === 0 && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Keine Anschlüsse.</td></tr>}
        </tbody>
      </table>
      <div style={{ padding: "6px var(--form-pad)" }}>
        <Btn onClick={() => onChange([...pins, nextPin(pins)])}>Anschluss hinzufügen</Btn>
      </div>
    </div>
  );
}
