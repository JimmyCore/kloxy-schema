// Pieces the plant and sheet windows share: applying the core's answer, the drop-down field, the note on existing plants.

import { applyPages } from "../../commands/open";
import type { StructOut, StructureInfo } from "../ipc_structure";
import { Note } from "../../project/projectUi";
import { existingPlants } from "../structureLogic";

/** Take over the sheet list and message after a change (new sheets, changed titles, sheet kind). */
export function applyOut(o: StructOut, goto = 0) {
  applyPages(o.info, goto, o.message);
}

export const selectField = (v: string, onChange: (v: string) => void, options: { value: string; label: string }[], label: string) => (
  <select className="sg-input" value={v} aria-label={label} onChange={(e) => onChange(e.target.value)}>
    {options.length === 0 && <option value="">Keine gefunden</option>}
    {options.map((o) => (
      <option key={o.value} value={o.value}>{o.label}</option>
    ))}
  </select>
);

export const Plants = ({ info }: { info: StructureInfo }) => {
  const text = existingPlants(info.groups);
  return text === null ? null : <Note>{text}</Note>;
};
