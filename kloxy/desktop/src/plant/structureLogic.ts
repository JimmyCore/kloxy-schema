// Logic of the plant and sheet windows without React or DOM: input checks, the texts shown from the data, the edits of the
// levels table and the designation example.

import type { GroupInfo, LevelsInfo, PageProps, Recent } from "./ipc_structure";

/** A whole number typed into a field; anything else (empty, signs, letters) is NaN. */
export const parseCount = (s: string): number => (/^\d+$/.test(s.trim()) ? parseInt(s, 10) : NaN);

/** The sheet titles typed one per line, trimmed, without empty lines. */
export const titleRows = (text: string): string[] =>
  text
    .split("\n")
    .map((t) => t.trim())
    .filter(Boolean);

/** Note under the title list: how many sheets will be made. */
export const sheetCountNote = (n: number): string => `Ein Blatt je Zeile: ${n} ${n === 1 ? "Blatt" : "Blätter"}.`;

/** The plant's first letter follows the trade as long as the designation is short (H12 becomes L12). */
export const plantForTrade = (anl: string, letter: string): string => (anl.length <= 3 ? `${letter}${anl.replace(/^[A-Za-z]+/, "")}` : anl);

/** The "Neue Anlage" form can be submitted. */
export function newPlantReady(f: { anl: string; first: number; rows: string[]; form: string; isProject: boolean }): boolean {
  return !!f.anl.trim() && !isNaN(f.first) && f.rows.length > 0 && !!f.form && f.isProject;
}

/** The "Anlage / Ort ändern" form can be submitted: a sheet range in order and at least one value to change. */
export const changePlantReady = (from: number, to: number, doAnl: boolean, doOrt: boolean, isProject: boolean): boolean => !isNaN(from) && !isNaN(to) && from <= to && (doAnl || doOrt) && isProject;

/** Note listing the plants and places that exist; null when there are none. */
export function existingPlants(groups: GroupInfo[]): string | null {
  const list = groups.filter((g) => g.anl || g.ort);
  if (list.length === 0) return null;
  return `Vorhanden: ${list.map((g) => `${g.anl ? "=" + g.anl : ""}${g.ort ? " +" + g.ort : ""} (${g.pages.length} Bl.)`).join(", ")}`;
}

/** First and last sheet number of a group. */
export function groupRange(g: GroupInfo): { from: number; to: number } {
  const nums = g.pages.map((p) => p.num);
  return { from: Math.min(...nums), to: Math.max(...nums) };
}

/** Entry of the list "Blattbereich übernehmen": plant, place and the sheets of the group. */
export const groupLabel = (g: GroupInfo): string => `${g.anl ? "=" + g.anl : "ohne Anlage"}${g.ort ? " +" + g.ort : ""}, Blatt ${g.pages[0].num}–${g.pages[g.pages.length - 1].num}`;

/** Full designation as in the core (`KProject::full_designation`): function, plant, parent place, place, device. */
export function designation(anl: string, ort: string, fn: string, parent: string): string {
  const c = (s: string) => s.trim().replace(/^[=+-]+|[=+-]+$/g, "");
  return `${c(fn) ? "==" + c(fn) : ""}${c(anl) ? "=" + c(anl) : ""}${c(parent) ? "++" + c(parent) : ""}${c(ort) ? "+" + c(ort) : ""}-K1`;
}

/** Example designation from the first plant and the first place; empty without a plant. */
export const levelsExample = (lv: LevelsInfo | null): string => (lv && lv.plants[0] ? designation(lv.plants[0].anl, lv.places[0]?.ort ?? "", lv.plants[0].function, lv.places[0]?.parent ?? "") : "");

/** The plants table with the name of plant `i` replaced. */
export const withPlantName = (lv: LevelsInfo, i: number, name: string): LevelsInfo => ({ ...lv, plants: lv.plants.map((q, k) => (k === i ? { ...q, name } : q)) });

/** The plants table with the parent function of plant `i` replaced. */
export const withPlantFunction = (lv: LevelsInfo, i: number, fn: string): LevelsInfo => ({ ...lv, plants: lv.plants.map((q, k) => (k === i ? { ...q, function: fn } : q)) });

/** The places table with the parent place of place `i` replaced. */
export const withPlaceParent = (lv: LevelsInfo, i: number, parent: string): LevelsInfo => ({ ...lv, places: lv.places.map((q, k) => (k === i ? { ...q, parent } : q)) });

/** The fields of the sheet properties form. */
export interface PageForm {
  title: string;
  anl: string;
  ort: string;
  idx: string;
}

/** Title, plant, place or index differ from what the sheet has. */
export const pageFormChanged = (p: PageProps | null, f: PageForm): boolean => !!p && (f.title !== p.title || f.anl !== p.anl || f.ort !== p.ort || f.idx !== p.idx);

/** The sheet kind differs from what the sheet has. */
export const pageKindChanged = (p: PageProps | null, kind: string): boolean => !!p && kind !== p.kind;

/** Hint under the window title of the sheet properties. */
export function pagePropsHint(p: PageProps | null): string {
  return p?.plant_name ? `Anlage =${p.anl}: ${p.plant_name}` : p && !p.is_project ? "Einzeldokument: Anlage, Ort und Index gibt es nur in Projekten." : "Ändert sich Anlage oder Ort, folgen die Kennzeichen der Geräte auf dem Blatt.";
}

/** Note under the sheet kind: what "automatic" resolved to, or that the kind was chosen. */
export function kindNote(kind: string, shown: PageProps["shown"]): string {
  return kind === "auto" ? `Wird erkannt: ${shown === "prinzip" ? "Prinzipschema" : shown === "liste" ? "Listenblatt" : "Stromlaufplan"}.` : "Gewählt";
}

/** Date of a recent project (seconds since 1970) as day.month.year; empty without a date. */
export const when = (t: number): string => (t ? new Date(t * 1000).toLocaleDateString("de-CH", { day: "2-digit", month: "2-digit", year: "numeric" }) : "");

/** Tooltip of a recent project; a missing folder says so. */
export const recentTitle = (r: Pick<Recent, "path" | "exists">): string => (r.exists ? r.path : `${r.path}\nDen Ordner gibt es nicht mehr.`);

/** Message for a click on a recent project whose folder is gone. */
export const recentGoneMessage = (r: Pick<Recent, "name">): string => `${r.name}: den Ordner gibt es nicht mehr.`;
