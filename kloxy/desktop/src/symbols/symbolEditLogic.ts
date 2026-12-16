// Logic of the symbol editor without React or DOM: pins, kinds, the classification form, and the requests the editor
// sends to the core when it saves.

import type { DrawField, DrawShape, Pin, SymEditInput, SymKind, SymOverview, SymSaveInput, SymRow, SymSelection } from "./ipcLibrary";
import { GRAPHIC, kindText, sameKind, type SymKindOf } from "./symbolKinds";
import type { SymPlace } from "./ipc";

// ------------------------------------------------------------------ Pins

/** Smallest free number as a name for a new pin (no duplicates after deleting a middle one). */
export function freePinName(pins: { name: string }[]): string {
  const used = new Set(pins.map((p) => p.name));
  let n = 1;
  while (used.has(String(n))) n++;
  return String(n);
}

/** A new pin: the next free name, 20 to the right of the last pin (at the origin for the first). */
export function nextPin(pins: Pin[]): Pin {
  const last = pins[pins.length - 1];
  return { name: freePinName(pins), x: last ? last.x + 20 : 0, y: last ? last.y : 0 };
}

/** Pins with pin `i` changed. */
export const patchPin = (pins: Pin[], i: number, patch: Partial<Pin>): Pin[] => pins.map((p, k) => (k === i ? { ...p, ...patch } : p));

// ------------------------------------------------------------------ Kinds

/** Row of the kinds table for a kind: same role, and the same family (`Ger_M` matches `Ger_*`). */
export function kindRow(kinds: SymKind[], kind: SymKindOf): SymKind | undefined {
  const f = kind.family.trim();
  const mine = kinds.filter((r) => r.role === kind.role);
  return mine.find((r) => r.family === f) ?? mine.find((r) => r.family.endsWith("*") && f.startsWith(r.family.slice(0, -1)) && f.length === r.family.length);
}

/** The kind of a table row, with the letter filled in for kinds with a designation letter. */
export const concreteKind = (r: SymKind, letter: string): SymKindOf => ({ role: r.role, family: r.family.replace("*", letter || r.letter) });

/** Designation letter of a kind with a free letter, empty otherwise. */
export function kindLetter(row: SymKind | undefined, value: SymKindOf | null): string {
  return row?.letter_free && value ? value.family.slice(row.family.length - 1) : "";
}

/** Name of a kind for lists: the table row (with the letter of a device), or role and family when no row has it. */
export function kindLabel(kinds: SymKind[], kind: SymKindOf): string {
  const row = kindRow(kinds, kind);
  if (!row) return kindText(kind);
  const letter = kindLetter(row, kind);
  return letter ? `${row.label} ${letter}` : row.label;
}

/** `<select>` value of a kind that is in no row of the table. */
export const RAW_KIND = "__raw";

/** The `<select>` value for a kind: automatic, the table row, or `RAW_KIND` when it is in no row. */
export function kindSelectValue(value: SymKindOf | null, row: SymKind | undefined, auto: string): string {
  return value === null ? auto : row ? row.key : RAW_KIND;
}

/** The kind a `<select>` choice stands for: `null` for automatic, the row's kind, or the current kind for `RAW_KIND`. */
export function kindFromSelect(kinds: SymKind[], chosen: string, auto: string, current: SymKindOf | null): SymKindOf | null {
  const r = kinds.find((k) => k.key === chosen);
  return chosen === auto ? null : r ? concreteKind(r, "") : current;
}

/** The letter field only takes letters, upper case. */
export const cleanLetter = (t: string) => t.toUpperCase().replace(/[^A-Z]/g, "");

// ------------------------------------------------------------------ Classification form

/** Words from `Pumpe, Ventilator`. */
export const wordList = (t: string) => t.split(/[,;]/).map((w) => w.trim()).filter(Boolean);

/** The classification form's fields. */
export interface PlaceFields {
  fach: string;
  words: string;
  /** family typed by hand (empty: from the name) */
  family: string;
  /** the symbol stands alone, no family */
  alone: boolean;
  variant: string;
}

/** Form fields from what the core knows. */
export function placeFields(r: SymPlace): PlaceFields {
  return { fach: r.set ? r.fach : "", words: r.words.join(", "), family: r.familie === "-" ? "" : r.familie, alone: r.familie === "-", variant: r.variante };
}

/** The family value the core stores: `-` for alone, else the typed name. */
export const familyValue = (f: Pick<PlaceFields, "alone" | "family">) => (f.alone ? "-" : f.family.trim());

/** The form differs from what is stored. */
export function placeDirty(p: SymPlace, f: PlaceFields): boolean {
  return f.fach !== (p.set ? p.fach : "") || wordList(f.words).join(", ") !== p.words.join(", ") || familyValue(f) !== p.familie || f.variant.trim() !== p.variante;
}

/** What the form sends when saving. */
export function placeInput(f: PlaceFields): { fach: string; words: string[]; familie: string; variante: string } {
  return { fach: f.fach, words: wordList(f.words), familie: familyValue(f), variante: f.variant.trim() };
}

// ------------------------------------------------------------------ Library tab: editing and saving

/** The fields of the symbol being edited in the library tab. */
export interface EditState {
  id: string;
  name: string;
  group: string;
  groupName: string;
  kind: SymKindOf;
  typ: string;
  pins: Pin[];
}

/** Edit fields of a symbol (the pins are copied). */
export const editState = (s: SymRow): EditState => ({ id: s.id, name: s.name, group: s.group, groupName: s.group_name, kind: s.kind, typ: s.article_group, pins: s.pins.map((p) => ({ ...p })) });

/** Library folder to write to: the opened one when it is editable and not the company library, else the default (empty). */
export function libArgOf(ov: Pick<SymOverview, "editable" | "library" | "company_library"> | null): string {
  return ov && ov.editable && ov.library !== ov.company_library ? ov.library : "";
}

/** Request for saving the edited symbol: the group only when it moved, the article group only when it changed. */
export function editInput(ed: EditState, sel: Pick<SymRow, "group" | "article_group">, libArg: string): SymEditInput {
  const moved = ed.group !== sel.group;
  return { id: ed.id, name: ed.name, group: moved ? ed.group : null, group_name: ed.groupName, kind: ed.kind, pins: ed.pins, library: libArg, typ: ed.typ !== sel.article_group ? ed.typ : null };
}

/** The "save selection" tab's fields. */
export interface SaveState {
  name: string;
  group: string;
  groupName: string;
  kind: SymKindOf | null;
  pins: Pin[];
  source: string;
  anchor: "oben" | "mitte";
  fields: boolean;
}

/** The group a new symbol goes to when the library has the group "E". */
export const ownGroup = (ov: Pick<SymOverview, "groups"> | null) => (ov?.groups.some((g) => g.code === "E") ? "E" : "");

/** Fields for saving a copy of a symbol. */
export function copyState(s: Pick<SymRow, "id" | "name">, ov: Pick<SymOverview, "groups"> | null): SaveState {
  return { name: `${s.name} (Kopie)`, group: ownGroup(ov), groupName: "Eigene Symbole", kind: null, pins: [], source: s.id, anchor: "oben", fields: false };
}

/** Saving the selection needs a name, a source, an editable library. */
export function canSaveSelection(sv: Pick<SaveState, "name" | "source">, selKind: SymSelection["kind"] | undefined, editable: boolean): boolean {
  return !!sv.name.trim() && (!!sv.source || selKind === "geraet" || selKind === "formen") && editable;
}

/** Request for saving the selection (or a source symbol) as a new symbol. */
export function saveInput(sv: SaveState, libArg: string): SymSaveInput {
  return { name: sv.name, group: sv.group, group_name: sv.groupName, kind: sv.kind, pins: sv.pins.length ? sv.pins : null, source: sv.source, anchor: sv.anchor, fields: sv.fields, library: libArg };
}

/** What the "save selection" tab says about the source of the new symbol. */
export function sourceText(s: Pick<SymSelection, "kind" | "symbol_id" | "shapes"> | undefined): string {
  return s?.kind === "geraet" ? `Gerät ${s.symbol_id}: Zeichnung, Felder und Anschlüsse werden kopiert` : s?.kind === "formen" ? `${s.shapes} Formen aus dem Blatt, Einfügepunkt oben in der Mitte` : "Nichts gewählt: im Blatt ein Gerät oder Formen wählen, dann dieses Fenster öffnen";
}

/** Text of an empty library table. */
export function emptyListText(ov: Pick<SymOverview, "total" | "editable" | "company_exists">, q: string): string {
  return ov.total === 0 && !q ? (ov.editable && !ov.company_exists ? "Die Firmenbibliothek entsteht beim ersten Speichern." : "Keine Symbole.") : "Nichts gefunden.";
}

/** Text of a symbol's use count: `2 Geräte`, `1 Gerät`. */
export const devicesLabel = (n: number) => `${n} ${n === 1 ? "Gerät" : "Geräte"}`;

/** Argument of `sym.edit` for replacing a symbol by another in the whole project (`old` equal to `neu`: take over the changed drawing). */
export const replaceArg = (old: string, neu: string, lib: string) => `aktion=ersetzen;alt=${old};id=${neu}${lib ? `;bibliothek=${lib}` : ""}`;

// ------------------------------------------------------------------ Drawing tab

/** The symbol on the drawing surface; `id` empty = new (`template`: from the template of a kind); `own`: it is in the editable
 * library, `lib`: write there; `kind`, `typ`: kind and article group as they will be saved; `kind0`, `typ0`: as loaded. */
export interface DrawFor {
  id: string;
  name: string;
  own: boolean;
  lib: string;
  template: string;
  kind: SymKindOf;
  typ: string;
  kind0: SymKindOf;
  typ0: string;
}

/** The drawing has unsaved changes: shapes, pins, fields, or a changed kind or article group. */
export function drawDirty(flags: { shapes: boolean; pins: boolean; fields: boolean }, d: Pick<DrawFor, "kind" | "kind0" | "typ" | "typ0"> | null): boolean {
  return flags.shapes || flags.pins || flags.fields || (!!d && (!sameKind(d.kind, d.kind0) || d.typ !== d.typ0));
}

/** The line above the drawing surface. */
export function drawTitle(d: Pick<DrawFor, "id" | "name" | "own" | "template"> | null, dirty: boolean, kinds: Pick<SymKind, "key" | "label">[]): string {
  const base = d?.id ? `${d.id} ${d.name}${d.own ? "" : " (nur lesbar: als neues Symbol speichern)"}` : d?.template ? `Neues Symbol: ${kinds.find((k) => k.key === d.template)?.label ?? d.template}` : "Neues Symbol";
  return `${base}${dirty ? ", geändert" : ""}`;
}

/** The drawing surface's content as the editor holds it. */
export interface DrawDoc {
  pins: Pin[];
  shapes: DrawShape[];
  fields: DrawField[];
}

/** Request for saving a changed drawing into its symbol: only what changed is sent. */
export function drawSaveInput(d: DrawFor, doc: DrawDoc, dirty: { shapes: boolean; fields: boolean }): SymEditInput {
  return {
    id: d.id,
    name: null,
    group: null,
    group_name: "",
    kind: sameKind(d.kind, d.kind0) ? null : d.kind,
    pins: doc.pins,
    draw: dirty.shapes ? doc.shapes : null,
    field_boxes: dirty.fields ? doc.fields : null,
    typ: d.typ !== d.typ0 ? d.typ : null,
    library: d.lib,
  };
}

/** Request for saving the drawing as a new symbol. A drawing without fields of its own (new, not from a template) gets the usual ones. */
export function drawSaveAsNewInput(d: DrawFor | null, doc: DrawDoc, name: string, ov: Pick<SymOverview, "groups"> | null, libArg: string): SymSaveInput {
  const autoFields = !d?.id && !d?.template && doc.fields.length === 0;
  return {
    name,
    group: ownGroup(ov),
    group_name: "Eigene Symbole",
    kind: d && (d.template || !sameKind(d.kind, GRAPHIC)) ? d.kind : null,
    pins: doc.pins,
    source: d?.id ?? "",
    template: d?.template ?? "",
    anchor: "oben",
    fields: autoFields,
    field_boxes: autoFields ? null : doc.fields,
    typ: d?.typ ? d.typ : null,
    library: libArg,
    draw: doc.shapes,
  };
}
