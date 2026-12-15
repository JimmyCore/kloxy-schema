// Pure logic of the company standard in the settings window: the change log, the differences a project is offered, and the
// answers of the assistant for a new company. No React, no DOM.

import type {
  ChangeKind,
  CompanyCreated,
  ConductorColours,
  DesignationLetters,
  Existing,
  NewCompany,
  PaperChoice,
  SettingDef,
  StandardChange,
  StandardDifference,
  StandardLogEntry,
  StandardOverview,
  StandardStatus,
} from "./ipc";
import { valueSummary } from "./windowLogic";

// ---------------------------------------------------------------- values

/** A value as one short piece of text for a line of the log. */
export function valueText(value: unknown): string {
  if (value === null || value === undefined) return "Vorgabe";
  if (typeof value === "boolean") return value ? "ein" : "aus";
  if (typeof value === "number") return String(value).replace(".", ",");
  if (typeof value === "string") return value === "" ? "leer" : value;
  return valueSummary(value);
}

/** The name of a setting for a line; a key that is no setting of the registry is shown as it is. */
export const labelOf = (defs: readonly SettingDef[], key: string): string => defs.find((d) => d.key === key)?.label ?? key;

/** The file of a path in the standard: "Formulare/A3.ewp" shows as "A3.ewp". */
export const fileName = (path: string): string => path.split(/[\\/]/).pop() || path;

/** What happened to a file of the standard, from its fingerprints before and after. */
export function fileAction(old: unknown, now: unknown): "neu" | "entfernt" | "geändert" {
  if (old === null || old === undefined) return "neu";
  if (now === null || now === undefined) return "entfernt";
  return "geändert";
}

/** One change of the log in one line. */
export function changeText(c: StandardChange, defs: readonly SettingDef[]): string {
  const kind: ChangeKind = c.kind;
  if (kind === "file") return `${c.key}: ${fileAction(c.old, c.new)}`;
  const name = labelOf(defs, c.key);
  if (kind === "lock") return c.new === false ? `${name}: freigegeben` : `${name}: festgelegt`;
  return `${name}: ${valueText(c.old)} → ${valueText(c.new)}`;
}

// ---------------------------------------------------------------- the log

/** One line of the change log: the version, who and when, and what was said about it. */
export interface LogRow {
  version: number;
  title: string;
  who: string;
  date: string;
  note: string;
  changes: number;
}

export function logRows(log: readonly StandardLogEntry[]): LogRow[] {
  return log.map((e) => ({ version: e.version, title: `Version ${e.version}`, who: e.author || "", date: e.date, note: e.note, changes: e.changes?.length ?? 0 }));
}

/** The lines of one version: what changed, old to new. */
export const changeLines = (entry: StandardLogEntry | undefined, defs: readonly SettingDef[]): string[] => (entry?.changes ?? []).map((c) => changeText(c, defs));

/** The line above the log: the version of the standard and where it is, or that there is none. */
export function overviewLine(o: StandardOverview): string {
  if (!o.exists) return "Der Firmenordner hat noch keinen Standard";
  return o.name ? `Firmenstandard ${o.version}, ${o.name}` : `Firmenstandard ${o.version}`;
}

/** What the next change is logged under. */
export const authorLine = (o: StandardOverview): string => (o.author === "unbekannt" ? "Änderungen erscheinen ohne Namen (Einstellungen, Daten: Name im Änderungsprotokoll)" : `Änderungen erscheinen unter ${o.author}`);

// ---------------------------------------------------------------- the project and its version

/** The line of the project's block: which version it follows and what is offered. */
export function followLine(s: StandardStatus): string {
  if (!s.project) return "Kein Projekt geöffnet";
  if (s.error) return s.error;
  if (!s.exists) return "Die Firma hat noch keinen Standard";
  if (s.text) return s.text;
  return s.followed === null ? `Firmenstandard ${s.version}` : `Das Projekt folgt dem Firmenstandard ${s.followed}`;
}

/** Which buttons the project's block offers now. */
export interface FollowActions {
  /** look at the differences and take the version over */
  review: boolean;
  /** leave the project at the version it has */
  keep: boolean;
  /** the project follows none yet: hold the version of the folder */
  hold: boolean;
}

export function followActions(s: StandardStatus): FollowActions {
  const ready = s.project && s.exists && !s.error;
  return { review: ready && s.newer, keep: ready && s.offered, hold: ready && s.followed === null };
}

/** The text of the notice at the foot of the window: only when the project is offered a version. */
export const footerNotice = (s: StandardStatus | null): string => (s && s.project && s.offered ? s.text : "");

/** One row of the differences. */
export interface DiffRow {
  key: string;
  label: string;
  /** old, arrow, new in one line */
  text: string;
  /** what the project does with it: empty when it just follows */
  flag: string;
  kind: ChangeKind;
}

/** The note a row carries: the project's own value stays, or the company fixed the value now. */
export function diffFlag(d: StandardDifference): string {
  if (d.masked) return "Von der Firma festgelegt";
  if (d.overridden) return "Projekt überschreibt";
  return "";
}

export function diffRows(items: readonly StandardDifference[]): DiffRow[] {
  return items.map((d) => ({
    key: `${d.kind}:${d.key}`,
    label: d.kind === "file" ? d.label || fileName(d.key) : d.label,
    text: d.kind === "file" ? fileAction(d.old, d.new) : d.kind === "lock" ? (d.new === false ? "freigegeben" : "festgelegt") : `${valueText(d.old)} → ${valueText(d.new)}`,
    flag: diffFlag(d),
    kind: d.kind,
  }));
}

/** How many differences the project's own values keep. */
export const overridden = (items: readonly StandardDifference[]): number => items.filter((d) => d.overridden && !d.masked).length;

/** How many things on the sheets that exist the version would change (tags renamed by a new table of letters). */
export const touchedCount = (items: readonly StandardDifference[]): number => items.reduce((n, d) => n + (d.effect && !d.overridden ? d.effect.count : 0), 0);

/** The headline of the update dialog. */
export function updateHeadline(s: StandardStatus, count: number): string {
  const from = s.followed === null ? "keiner Version" : `Version ${s.followed}`;
  const things = count === 1 ? "1 Unterschied" : `${count} Unterschiede`;
  return `Von ${from} zu Version ${s.version}: ${things}`;
}

/** The second line: what the version does to the sheets that exist, and what the project keeps. */
export function updateDetail(items: readonly StandardDifference[]): string {
  const parts: string[] = [];
  const touched = touchedCount(items);
  if (touched > 0) parts.push(touched === 1 ? "1 Kennzeichen würde umbenannt" : `${touched} Kennzeichen würden umbenannt`);
  const own = overridden(items);
  if (own > 0) parts.push(own === 1 ? "1 eigener Wert des Projekts bleibt" : `${own} eigene Werte des Projekts bleiben`);
  return parts.join(", ");
}

/** What the buttons of the update dialog say; both take the version over, the first leaves the tags of the sheets alone. */
export const UPDATE_ACTIONS: { id: string; existing: Existing; label: string; title: string }[] = [
  { id: "keep", existing: "keep", label: "Nur für Neues", title: "Das Projekt folgt der Version, vorhandene Kennzeichen bleiben" },
  { id: "follow", existing: "follow", label: "Übernehmen und anwenden", title: "Alles Vorhandene folgt der Version, ein Schritt zum Rückgängigmachen" },
];

// ---------------------------------------------------------------- the assistant

export const LETTERS: { id: DesignationLetters; label: string }[] = [
  { id: "iec2009", label: "IEC 81346-2 (2009)" },
  { id: "iec2020", label: "IEC 81346-2 (2020)" },
  { id: "din40719", label: "DIN 40719" },
];

export const COLOURS: { id: ConductorColours; label: string }[] = [
  { id: "ch", label: "Schweiz (NIV)" },
  { id: "en60204", label: "EN 60204-1 (Maschinen)" },
];

export const PAPERS: { id: PaperChoice; label: string }[] = [
  { id: "a3_landscape", label: "A3 quer" },
  { id: "a4_portrait", label: "A4 hoch" },
];

/** What the assistant asks, with the Swiss defaults already chosen. */
export interface SetupForm {
  dir: string;
  name: string;
  address: string;
  logo: string;
  manager: string;
  letters: DesignationLetters;
  colours: ConductorColours;
  paper: PaperChoice;
}

export const emptySetup = (manager = ""): SetupForm => ({ dir: "", name: "", address: "", logo: "", manager, letters: "iec2009", colours: "ch", paper: "a3_landscape" });

/** What is missing before the assistant can start; empty when it can. */
export function setupProblem(f: SetupForm): string {
  if (!f.name.trim()) return "Der Firmenname fehlt";
  if (!f.manager.trim()) return "Der Name der Person, die den Standard pflegt, fehlt";
  if (!f.dir.trim()) return "Der Ordner fehlt";
  return "";
}

/** What the core receives; an empty logo is none. */
export const setupSpec = (f: SetupForm): NewCompany => ({ dir: f.dir.trim(), name: f.name.trim(), address: f.address.trim(), logo: f.logo.trim() || null, manager: f.manager.trim(), letters: f.letters, colours: f.colours, paper: f.paper });

/** A folder name from the company name: no characters a folder cannot have. */
export const folderName = (name: string): string => name.replace(/[<>:"/\\|?*\u0000-\u001f]/g, "").replace(/\s+/g, " ").trim().replace(/[. ]+$/, "");

/** The folder the assistant suggests below the one the person chose: the company name. */
export function suggestedDir(parent: string, name: string): string {
  const leaf = folderName(name);
  if (!parent.trim() || !leaf) return parent.trim();
  const sep = parent.includes("\\") ? "\\" : "/";
  return `${parent.trim().replace(/[\\/]+$/, "")}${sep}${leaf}`;
}

/** The line that says what the assistant made. */
export function createdLine(c: CompanyCreated): string {
  return `Firma eingerichtet: ${c.forms.length} Formulare, ${c.templates.length} Vorlagen, ${c.lists.length} Listen`;
}

/** The settings of the user after a company was set up: the new folder, and this person maintains its standard. */
export const setupPatch = (f: SetupForm, created: CompanyCreated) => ({ paths: { company_dir: created.dir, standard_manager: true, manager_name: f.manager.trim() } });
