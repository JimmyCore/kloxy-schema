// Pure logic of the cabinet and macro windows: lengths, places on a rail, macro names.

import type { CabRailInfo, MacroInfo } from "./ipc";

export const mm = (v: number) => `${Math.round(v)} mm`;

/** Places to insert on a rail, not counting the selected device. */
export function slots(rail: CabRailInfo | undefined, sym: number | null) {
  const others = (rail?.groups ?? []).filter((g) => g.sym !== sym).length;
  return others + 1;
}

/** Name as the core takes it in an argument (no `;` and `=`), trimmed. */
export const macroName = (name: string) => name.replace(/[;=]/g, "").trim();

/** An entry of the same kind and name (any case) is already saved and would be replaced. */
export const macroClash = (list: MacroInfo[], kind: "makro" | "netz", name: string) =>
  list.some((m) => m.kind === kind && m.name.toLowerCase() === name.toLowerCase());
