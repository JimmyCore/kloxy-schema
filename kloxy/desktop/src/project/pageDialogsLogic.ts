// Pure logic of the sheet dialogs (move, remove, insert, new project, texts, forms). No React, no DOM.

import type { FormField } from "../state";

/** A sheet number from an input: digits only, else NaN. */
export const num = (s: string): number => (/^\d+$/.test(s.trim()) ? parseInt(s, 10) : NaN);

/** The last two parts of a path for display. */
export const base = (p: string): string => p.split(/[\\/]/).slice(-2).join("\\") || "Nicht gewählt";

/** "3, 140-142" gives [3, 140, 141, 142]; invalid gives null. */
export function parsePages(s: string): number[] | null {
  const out: number[] = [];
  for (const part of s.split(/[,;\s]+/).filter(Boolean)) {
    const m = /^(\d+)(?:\s*[-–]\s*(\d+))?$/.exec(part);
    if (!m) return null;
    const a = Number(m[1]);
    const b = m[2] ? Number(m[2]) : a;
    if (b < a || b - a > 500) return null;
    for (let i = a; i <= b; i++) out.push(i);
  }
  return out.length ? [...new Set(out)] : null;
}

// ---------------------------------------------------------------- move, insert, new project

export const moveDisabled = (to: string, from: number): boolean => isNaN(num(to)) || num(to) === from;

export const insertDisabled = (n: string, src: string, srcNum: number): boolean => isNaN(num(n)) || !src || !srcNum;

export const newProjectDisabled = (name: string, folder: string, template: string, form: string, format = "ewf"): boolean => !name.trim() || !folder || !format || (format === "ewf" && (!template || !form));

// ---------------------------------------------------------------- remove sheets

type NumberedPage = { num: number; title: string };

/** The wanted sheets split into those that exist and those that do not. */
export function splitPages(list: number[] | null, pages: NumberedPage[]): { known: number[]; missing: number[] } {
  const exists = (x: number) => pages.some((p) => p.num === x);
  return { known: list?.filter(exists) ?? [], missing: list?.filter((x) => !exists(x)) ?? [] };
}

/** The line under the input: a hint for the format, the sheet title for one sheet, else the count. */
export function removeSummary(list: number[] | null, known: number[], missing: number[], pages: NumberedPage[]): string {
  const one = known.length === 1 ? pages.find((p) => p.num === known[0]) : undefined;
  if (list === null) return "Nummern mit Komma, Bereiche mit Bindestrich";
  if (one) return `${one.num} ${one.title}`;
  return `${known.length} Blätter${missing.length ? `, ${missing.join(", ")} gibt es nicht` : ""}`;
}

export const removeLabel = (count: number): string => (count > 1 ? `${count} Blätter entfernen` : "Entfernen");

/** The sheet to show after removing: the next one after the first removed, else the last, else 0. */
export function sheetAfterRemove(remaining: { num: number }[], firstRemoved: number): number {
  return remaining.find((p) => p.num > firstRemoved)?.num ?? remaining[remaining.length - 1]?.num ?? 0;
}

// ---------------------------------------------------------------- texts

/** The text size from an input (a decimal comma is allowed). */
export const textSize = (size: string): number => parseFloat(size.replace(",", "."));

/** A new text needs content and a size between 4 and 72 pt. */
export const newTextInvalid = (text: string, sz: number): boolean => !text.trim() || !(sz >= 4 && sz <= 72);

/** Argument of `tool.text.commit` and `text.set`: a number, a line break, the text. */
export const textArg = (head: number, text: string): string => `${head}\n${text}`;

// ---------------------------------------------------------------- generic form

export const formValues = (fields: FormField[]): Record<string, string> => Object.fromEntries(fields.map((f) => [f.key, f.value]));

/** Argument of the form command: set fields as `key=value`, checked boxes as `key=ja`, bare fields as the value. */
export function formArg(fields: FormField[], vals: Record<string, string>): string {
  const parts: string[] = [];
  for (const f of fields) {
    const v = (vals[f.key] ?? "").trim();
    if (f.kind === "check") {
      if (v === "ja") parts.push(`${f.key}=ja`);
    } else if (v) parts.push(f.bare ? v : `${f.key}=${v.replace(/;/g, ",")}`);
  }
  return parts.join(";");
}

// ---------------------------------------------------------------- change the form of sheets

type Effect = { page: number; outside: unknown[]; moved: unknown[]; references: number };

/** One line per sheet the new form changes something on; sheets it leaves as they are are not listed. */
export function swapLines(sheets: Effect[]): string[] {
  return sheets
    .filter((s) => s.moved.length || s.outside.length)
    .map((s) => {
      const parts: string[] = [];
      if (s.moved.length) parts.push(`${s.moved.length} ${s.moved.length === 1 ? "Gerät" : "Geräte"} in anderem Pfad`);
      if (s.outside.length) parts.push(`${s.outside.length} ausserhalb der Zeichenfläche`);
      return `Blatt ${s.page}: ${parts.join(", ")}`;
    });
}

/** What the change does in total. */
export function swapSummary(sheets: Effect[]): string {
  const moved = sheets.reduce((n, s) => n + s.moved.length, 0);
  const refs = sheets.reduce((n, s) => n + s.references, 0);
  const out = sheets.reduce((n, s) => n + s.outside.length, 0);
  if (!moved && !out) return sheets.length === 1 ? "Das Blatt behält seine Pfade." : `Alle ${sheets.length} Blätter behalten ihre Pfade.`;
  const parts = [`${moved} ${moved === 1 ? "Gerät wechselt" : "Geräte wechseln"} den Pfad`];
  if (refs) parts.push(`${refs} ${refs === 1 ? "Verweis folgt" : "Verweise folgen"}`);
  if (out) parts.push(`${out} ${out === 1 ? "Element liegt" : "Elemente liegen"} ausserhalb`);
  return `${parts.join(", ")}.`;
}
