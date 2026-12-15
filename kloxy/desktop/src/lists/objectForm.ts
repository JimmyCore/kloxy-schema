// The properties of one project article or data point from a list: which object the chosen rows name, and the cell
// that sets one field. Pure functions, tested in node.

import type { CellSet, ObjectField } from "../project/ipc";
import type { RowRef } from "./gridLogic";

/** The one object of the project file the rows show; none when they show none or several. */
export function oneObject(refs: RowRef[]): string | null {
  const ids = new Set(refs.flatMap((r) => r.objects ?? []));
  return ids.size === 1 ? [...ids][0] : null;
}

/** The cell that sets `value` in the field `f` of the object; none when nothing changes. */
export function fieldCell(object: string, f: ObjectField, value: string): CellSet | null {
  if (value.trim() === f.value.trim()) return null;
  return { field: f.field, syms: [], value, objects: [object] };
}

/** The values a choice field offers: its own, plus empty where the field may be left empty, and the current one. */
export function choiceValues(f: ObjectField): string[] {
  const empty = f.field === "plant" || f.field === "cabinet" ? [""] : [];
  const all = [...empty, ...f.choices];
  return all.includes(f.value) ? all : [f.value, ...all];
}
