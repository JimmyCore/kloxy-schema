// Logic of the I/O and principle windows without React or DOM: the argument strings of the `io.*` and `pr.*` commands,
// the choices the windows start with, their validation, and the catalog filter.

import type { AggregateChoice, AggregateDefaults, AggregateType, CatStatus, ChannelInfo, ControllerInfo, DatapointTemplate, MediumInfo, ParamDef, Product, ReconFinding } from "./ipc_plant";

/** Value for a command argument: `;` separates the parts and must not occur in a value. */
export const val = (s: string) => s.replace(/;/g, ",").trim();

/** Case, umlauts and accents do not matter (like the catalog search in the core). */
export const fold = (s: string) => s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/ß/g, "ss");

/** Every word of `query` occurs in `text`, in any order. */
export function matches(query: string, text: string): boolean {
  const t = fold(text);
  return fold(query).split(/\s+/).filter(Boolean).every((w) => t.includes(w));
}

export const STATUS: Record<CatStatus, string> = { draft: "Entwurf", released: "freigegeben", deprecated: "abgekündigt" };
export const FUNCTION: Record<string, string> = { A: "Alarm / Störung", B: "Betriebsmeldung", R: "Rückmeldung", S: "Schaltbefehl", X: "Messwert", Y: "Stellbefehl" };

// ------------------------------------------------------------------ Controller patterns and channels

/** Argument of `io.module` for creating, changing or removing a controller pattern. */
export function moduleArg(action: "anlegen" | "entfernen", name: string): string;
export function moduleArg(action: "aendern", name: string, to: string): string;
export function moduleArg(action: string, name: string, to?: string): string {
  return action === "aendern" ? `aktion=aendern;name=${val(name)};neu=${val(to ?? "")}` : `aktion=${action};name=${val(name)}`;
}

/** How a controller's channels are used: `DI 3/8  DO 1/4`. */
export const countsText = (c: Pick<ControllerInfo, "counts">) => c.counts.map((k) => `${k.kind} ${k.used}/${k.total}`).join("  ");

/** Label of a channel button: its pin and, when used, the device. */
export const channelLabel = (k: ChannelInfo) => `${k.pin}${k.used && k.device ? ` ${k.device}` : ""}`;

/** Tooltip of a channel button. */
export const channelHint = (k: ChannelInfo) => (k.used ? `belegt${k.device ? `: ${k.device}` : ""}` : "frei: Kanal zuweisen");

/** Text of a channel in the choice list. */
export const channelOption = (k: ChannelInfo) => `${k.pin}${k.used ? `, belegt${k.device ? `: ${k.device}` : ""}` : ""}`;

/** Text of a controller in the choice list. */
export const controllerOption = (x: Pick<ControllerInfo, "tag" | "name" | "page" | "matched">) => `${x.tag}, ${x.name} (Blatt ${x.page})${x.matched ? "" : ", nicht festgelegt"}`;

/** First free pin of a controller, empty when none is free or the controller is unknown. */
export function firstFreePin(controllers: ControllerInfo[], tag: string): string {
  return controllers.find((x) => x.tag === tag)?.channels.find((k) => !k.used)?.pin ?? "";
}

/** The controller and pin "Kanal zuweisen" starts with: the one asked for, else the first designated controller with a free
 * channel, else any controller with one. */
export function initialChannel(controllers: ControllerInfo[], pre: { ctrl: string; pin: string } | null): { ctrl: string; pin: string } {
  const free = (c: ControllerInfo) => c.channels.some((k) => !k.used);
  const first = controllers.find((c) => c.matched && free(c)) ?? controllers.find(free);
  const c = (pre && controllers.find((x) => x.tag === pre.ctrl)) || first;
  return { ctrl: c?.tag ?? "", pin: pre?.pin ?? c?.channels.find((k) => !k.used)?.pin ?? "" };
}

/** Argument of `io.assign`: a line from the channel to the device, optionally to a named pin. */
export function assignArg(ctrl: string, pin: string, device: string, devicePin: string): string {
  return `kanal=${val(ctrl)}:${val(pin)};geraet=${val(device)}${devicePin.trim() ? `;anschluss=${val(devicePin)}` : ""}`;
}

// ------------------------------------------------------------------ Sheets and export

/** The first sheet number is empty or digits only. */
export const firstBad = (first: string) => first.trim() !== "" && !/^\d+$/.test(first.trim());

/** Argument of `io.sheets`. */
export function sheetsArg(form: string, first: string): string {
  const parts: string[] = [];
  if (form) parts.push(`form=${val(form)}`);
  if (first.trim()) parts.push(`erstes=${first.trim()}`);
  return parts.join(";");
}

/** Sheet to show after writing: the chosen first one, else the first after the last. */
export const firstSheet = (first: string, next: number) => (first.trim() ? parseInt(first, 10) : next);

/** Argument of `io.excel`. */
export const excelArg = (path: string) => (path ? `pfad=${path.replace(/;/g, ",")}` : "");

/** Suggested file name of the I/O list from the name of the schematic's output. */
export const csvName = (base: string) => `${base.replace(/\.[^.\\/]+$/, "")}_E-A-Liste.csv`;

// ------------------------------------------------------------------ Aggregate

/** The type the aggregate window starts with: the one asked for, else the first. */
export function pickCode(choices: AggregateChoice[], pre: string | null): string {
  return (pre && choices.find((x) => x.code === pre)?.code) || choices[0]?.code || "";
}

/** The sheet preselected in the aggregate window: the current one when it is a principle sheet. */
export const initialPage = (principlePages: { num: number }[], cur: number) => (principlePages.some((p) => p.num === cur) ? String(cur) : "");

/** The sheet the proposals depend on: the chosen one, else the current one, else the first. */
export function refPage(page: string, pages: { num: number }[], cur: number): number {
  return page ? parseInt(page, 10) : pages.some((p) => p.num === cur) ? cur : (pages[0]?.num ?? 0);
}

/** Parameter values a type starts with: its defaults. */
export function defaultParams(choice: Pick<AggregateChoice, "params">): Record<string, string> {
  return Object.fromEntries(choice.params.map((p) => [p.key, p.default ?? ""]));
}

/** Products that belong to the chosen type. */
export function productsOf(products: Product[], choice: Pick<AggregateChoice, "type_id"> | undefined): Product[] {
  return products.filter((p) => choice?.type_id && p.aggregate_type === choice.type_id);
}

/** The column is invalid: not a number, below 1, or beyond the sheet's columns. Only checked with a sheet. */
export function columnBad(page: string, column: string, columns: number | null): boolean {
  const col = parseInt(column, 10);
  return !!page && (isNaN(col) || col < 1 || (columns !== null ? col > columns : false));
}

/** The number is not empty and not 1 to 4 digits. */
export const numberBad = (num: string) => num.trim() !== "" && !/^\d{1,4}$/.test(num.trim());

export interface AggregateForm {
  choice: Pick<AggregateChoice, "code" | "type_id" | "params">;
  name: string;
  /** chosen sheet, empty: only in the model */
  page: string;
  column: string;
  anl: string;
  num: string;
  /** the user typed the number (otherwise the core proposes it) */
  numSet: boolean;
  params: Record<string, string>;
  product: string;
}

/** Argument of `pr.aggregate`. */
export function aggregateArg(f: AggregateForm): string {
  const parts = [`typ=${val(f.choice.type_id ?? f.choice.code)}`];
  if (f.name.trim()) parts.push(`name=${val(f.name)}`);
  if (!f.page && f.anl.trim()) parts.push(`anlage=${val(f.anl)}`);
  if (f.numSet && f.num.trim()) parts.push(`nummer=${f.num.trim()}`);
  for (const p of f.choice.params) if ((f.params[p.key] ?? "").trim()) parts.push(`param.${p.key}=${val(f.params[p.key])}`);
  if (f.product) parts.push(`produkt=${val(f.product)}`);
  if (f.page) parts.push(`blatt=${f.page}`, `spalte=${parseInt(f.column, 10)}`);
  return parts.join(";");
}

/** The aggregate window cannot create yet. */
export function aggregateBlocked(f: { hasChoice: boolean; def: AggregateDefaults | null; colBad: boolean; numBad: boolean; page: string; anl: string }): boolean {
  return !f.hasChoice || !f.def || f.colBad || f.numBad || (!f.page && !f.anl.trim());
}

/** Label of a parameter: its name with the unit. */
export const paramLabel = (p: Pick<ParamDef, "label" | "unit">) => (p.unit ? `${p.label} (${p.unit})` : p.label);

// ------------------------------------------------------------------ Reconciliation

/** Warnings and notes among the findings. */
export function reconCounts(list: ReconFinding[]): { warn: number; notes: number } {
  const warn = list.filter((f) => f.severity === "warnung").length;
  return { warn, notes: list.length - warn };
}

// ------------------------------------------------------------------ Catalog

/** All text of an aggregate type that the catalog search looks at. */
export const typeText = (t: AggregateType) => `${t.code} ${t.name} ${t.category ?? ""} ${t.trades.join(" ")} ${t.note ?? ""} ${t.params.map((p) => p.label).join(" ")} ${t.datapoints.map((d) => d.text).join(" ")}`;

/** All text of a product that the catalog search looks at. */
export const productText = (p: Product) => `${p.maker} ${p.typ} ${p.article_no ?? ""} ${p.supplier ?? ""} ${p.etim ?? ""} ${p.aggregate_type}`;

/** Types that match the search words. */
export const filterTypes = (types: AggregateType[], q: string) => types.filter((t) => matches(q, typeText(t)));

/** Products that match the search words. */
export const filterProducts = (products: Product[], q: string) => products.filter((p) => matches(q, productText(p)));

/** A product's aggregate type in words (`code name`), or the raw id when the type is unknown. */
export function productTypeLabel(p: Pick<Product, "aggregate_type">, types: AggregateType[]): string {
  const t = types.find((x) => x.id === p.aggregate_type);
  return t ? `${t.code} ${t.name}` : p.aggregate_type;
}

/** A parameter of a type in words: label, unit, the choices or "freie Eingabe", the default. */
export function paramLine(p: ParamDef): string {
  return `${p.label}${p.unit ? ` (${p.unit})` : ""}: ${p.choices && p.choices.length ? p.choices.join(", ") : "freie Eingabe"}${p.default ? `, Vorgabe ${p.default}` : ""}`;
}

/** A target data point in words: function, text, whether required. */
export const datapointLine = (d: DatapointTemplate) => `${FUNCTION[d.function]}: ${d.text}${d.required ? ", erforderlich" : ""}`;

// ------------------------------------------------------------------ Pipe

/** Argument of `pr.pipe`: the medium, with a flow arrow and the short code only for a real medium. */
export function pipeArg(medium: string, arrow: string, label: boolean): string {
  const parts = [`medium=${val(medium)}`];
  if (medium && arrow) parts.push(`pfeil=${arrow}`);
  if (medium && label) parts.push("kuerzel=ja");
  return parts.join(";");
}

/** The media groups in the order they first appear. */
export const mediaGroups = (media: MediumInfo[]) => [...new Set(media.map((m) => m.group))];

/** CSS border of the line sample of a medium: width 2 to 4 px, dashed unless solid. */
export const sampleBorder = (m: Pick<MediumInfo, "size" | "dash" | "color">) => `${Math.max(2, Math.min(4, m.size))}px ${m.dash && m.dash !== "solid" ? "dashed" : "solid"} ${m.color}`;
