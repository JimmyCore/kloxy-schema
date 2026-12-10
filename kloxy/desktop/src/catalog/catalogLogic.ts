// Logic of the catalog window without React or DOM: number and money text, the checks of the product form, the messages
// after saving, exporting and importing, and the choices of the import preview.

import type { CatList, CatType, ImportPreview, ProductInput } from "./ipc";

/** A number in a text field (comma as decimal sign); empty for no value. */
export const numText = (n: number | null | undefined): string => (n === null || n === undefined ? "" : String(n).replace(".", ","));

/** A price with two decimals in Swiss format; empty for no price. */
export const money = (n: number | null): string => (n === null ? "" : n.toLocaleString("de-CH", { minimumFractionDigits: 2, maximumFractionDigits: 2 }));

/** File name of a path (either kind of separator). */
export const baseName = (p: string): string => p.split(/[\\/]/).pop() ?? p;

/** Column letters as in Excel: 0 gives A, 26 gives AA. */
export function columnLetter(i: number): string {
  let s = "";
  for (let n = i + 1; n > 0; n = Math.floor((n - 1) / 26)) s = String.fromCharCode(65 + ((n - 1) % 26)) + s;
  return s;
}

/** Type a new product starts with: the chosen filter, else the first type that is not discontinued. */
export function firstTypeId(types: CatType[] | undefined): string {
  const list = types ?? [];
  return list.find((t) => t.status !== "deprecated")?.id ?? list[0]?.id ?? "";
}

/** Error line of the list: files that could not be read (first three named). */
export function listError(data: CatList | null): string {
  return data && data.problems.length ? `${data.problems.length} Datei(en) nicht lesbar: ${data.problems.slice(0, 3).join("; ")}` : "";
}

/** Text of the empty product table: no products at all or a search without a hit. */
export const noProductsText = (total: number): string => (total === 0 ? "Noch keine Produkte. „Neues Produkt“ oder „Einlesen …“." : "Nichts gefunden.");

/** Hint of the empty catalog. */
export const emptyCatalogText = (exists: boolean): string => (exists ? "Der Katalog ist leer." : "Es gibt noch keinen Katalog.");

/** Message after the CSV export. */
export const exportMessage = (count: number, file: string): string => `${count} Produkte nach ${file} geschrieben.`;

/** A number field holds text that is not a number. */
export const badNumber = (text: string, parse: (s: string) => number | null): boolean => !!text.trim() && parse(text) === null;

/** What is wrong with the product form, empty when it can be saved. */
export function productProblem(typ: string, price: string, va: string, parse: (s: string) => number | null): string {
  if (!typ.trim()) return "Typ angeben.";
  return badNumber(price, parse) || badNumber(va, parse) ? "Preis und Leistung als Zahl eingeben." : "";
}

/** The product as it is sent to the core: numbers parsed, a new product starts as a draft. */
export const productToSave = (f: ProductInput, price: string, va: string, isNew: boolean, parse: (s: string) => number | null): ProductInput => ({ ...f, price: parse(price), va: parse(va), status: f.status ?? (isNew ? "draft" : null) });

/** Message after saving a product. */
export function savedMessage(f: { maker: string; typ: string }, r: { created: boolean; version: number; warnings: string[] }): string {
  return `Produkt ${f.maker} ${f.typ} ${r.created ? "angelegt" : "gespeichert"} (Stand ${r.version}).${r.warnings.length ? ` Hinweis: ${r.warnings.join("; ")}` : ""}`;
}

/** Title of the product window. */
export const productTitle = (isNew: boolean, p: Pick<ProductInput, "maker" | "typ">): string => (isNew ? "Neues Produkt" : `${p.maker} ${p.typ}`);

/** Hint of the product window. */
export const productHint = (isNew: boolean, p: Pick<ProductInput, "id" | "version">): string => (isNew ? "Die Kennung entsteht aus Hersteller und Typ. Ein neues Produkt ist zuerst ein Entwurf." : `Kennung ${p.id}, Stand ${p.version}. Jede Änderung steht im Änderungsprotokoll des Katalogs.`);

/** Label of a technical-data field: with its unit in brackets. */
export const paramLabel = (p: { label: string; unit?: string | null }): string => (p.unit ? `${p.label} (${p.unit})` : p.label);

/** The product's technical data with one value replaced. */
export const withData = (data: Record<string, string>, key: string, value: string): Record<string, string> => ({ ...data, [key]: value });

/** A preview row that the import would take over (new or changed), so it has a tick box. */
export const isImportable = (outcome: string): boolean => outcome === "neu" || outcome === "geändert";

/** The rows left out of the import with the row toggled: off becomes on and the other way round. */
export const toggleSkip = (skip: number[], row: number): number[] => (skip.includes(row) ? skip.filter((r) => r !== row) : [...skip, row]);

/** Number of articles the import would write: ticked new and changed rows plus the rows beyond the preview. */
export function importTotal(prev: ImportPreview | null, skip: number[]): number {
  if (!prev) return 0;
  const off = new Set(skip);
  return prev.rows.filter((r) => isImportable(r.outcome) && !off.has(r.row)).length + prev.rows_more;
}

/** The meaning of each column as an index-keyed table, as the request wants it. */
export const columnMap = (columns: string[] | undefined): Record<number, string> => Object.fromEntries((columns ?? []).map((c, i) => [i, c])) as Record<number, string>;

/** The distinct type codes of the preview (for the default aggregate choice). */
export const typeCodes = (types: { code: string }[] | undefined): string[] => [...new Set((types ?? []).map((t) => t.code))];

/** First non-empty sample value of a column. */
export const sampleValue = (sample: string[][], i: number): string => sample.map((r) => r[i]).find((v) => v) ?? "";

/** Header row typed by the user (counting from 1) as the zero-based row; null when it is not a row number. */
export function headerFromInput(text: string): number | null {
  const n = parseInt(text, 10);
  return n >= 1 ? n - 1 : null;
}

/** Hint of the import window: what the preview found. */
export function importHint(prev: ImportPreview | null): string {
  return prev ? `${prev.file}: ${prev.counts.new} neu, ${prev.counts.changed} geändert, ${prev.counts.unchanged} unverändert, ${prev.counts.skipped} übersprungen${prev.remembered ? ", Spalten wie beim letzten Mal" : ""}. Leere Zellen löschen nie etwas.` : "Datei wird gelesen …";
}

/** Message after the import, with the first two articles that could not be saved. */
export function importDoneMessage(d: { message: string; failed: [string, string][] }): string {
  return d.message + (d.failed.length ? ` Nicht gespeichert: ${d.failed.slice(0, 2).map((x) => `${x[0]} (${x[1]})`).join("; ")}` : "");
}

/** Note while no preview is there: the file is being read, or none was chosen. */
export const importWaitText = (req: { file: string } | null | undefined): string => (req ? `${baseName(req.file)} wird gelesen …` : "Keine Datei gewählt.");
