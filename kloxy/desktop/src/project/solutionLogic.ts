// The open schematic in its project (.kxp): what the status bar field says. Pure functions, tested in node.

/** A project fact, sent back unchanged with the choice (`{ attribute: "Bauherr" }`, `{ plant_name: "L01" }`). */
export type Fact = { attribute: string } | { plant_name: string } | { plant_function: string } | { place_within: string };

export type Choice = "into_project" | "use_project" | "later";

export interface SchematicRow {
  name: string;
  path: string;
  this: boolean;
  found: boolean;
}

export interface DeviationRow {
  fact: Fact;
  label: string;
  schematic: string;
  project: string | null;
  received: string | null;
}

/** An own data point of the schematic the project file holds differently; the key goes back with the choice. */
export interface OwnPointRow {
  key: string;
  schematic: string;
  project: string | null;
}

export interface ProjectState {
  open: boolean;
  file: string | null;
  name: string;
  error: string | null;
  schematics: SchematicRow[];
  deviations: DeviationRow[];
  own_points: OwnPointRow[];
  was_in_project: boolean;
  taken: number;
}

/** Text of the status bar field. */
export function fieldLabel(st: ProjectState | null): string {
  if (!st?.open) return "";
  if (st.error) return "Projekt nicht lesbar";
  if (!st.file) return "ohne Projekt";
  const n = openChoices(st);
  return n === 0 ? st.name : `${st.name}: ${n === 1 ? "1 Abweichung" : `${n} Abweichungen`}`;
}

/** Tooltip of the field: the project file, or why there is none. */
export function fieldTip(st: ProjectState | null): string {
  if (!st?.open) return "";
  if (st.error) return st.error;
  if (st.file) return `Projekt ${st.file}`;
  return st.was_in_project ? "Das Projekt dieses Schemas wurde nicht gefunden: Änderungen an Projektfeldern weichen vom Projekt ab." : "Das Schema gehört zu keinem Projekt.";
}

/** The field needs attention: deviations, an unreadable project, or a lost one. */
export function fieldWarns(st: ProjectState | null): boolean {
  return !!st?.open && (!!st.error || openChoices(st) > 0 || (!st.file && st.was_in_project));
}

/** What waits for the drafter's choice: deviations and own data points that differ from the project. */
export function openChoices(st: ProjectState): number {
  return st.deviations.length + st.own_points.length;
}

/** The project value of a deviation or an own data point; one the project does not know yet says so. */
export function projectValue(d: { project: string | null }): string {
  return d.project ?? "fehlt im Projekt";
}

/** The project changed too since the schematic last received it: both sides were edited. */
export function bothChanged(d: DeviationRow): boolean {
  return d.received !== null && d.received !== d.project;
}

/** Message after opening when project values came in. */
export function takenMessage(st: ProjectState | null): string {
  if (!st?.file || !st.taken) return "";
  return `${st.taken === 1 ? "1 Projektwert" : `${st.taken} Projektwerte`} ins Schema übernommen (Rückgängig: Strg+Z).`;
}

/** Same fact, for finding a row after a refresh. */
export const sameFact = (a: Fact, b: Fact) => JSON.stringify(a) === JSON.stringify(b);
