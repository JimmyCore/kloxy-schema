// Offers of the project in the window «Offerten» (as `kxcore::offers`): amounts the Swiss way, rates in percent,
// a new position, what keeps a draft from being saved. Pure functions, tested in node (desktop/tests/offers.test.ts).

export type OfferStatus = "draft" | "sent" | "accepted" | "declined";
export type Counted = "data-points" | "devices" | "terminals" | "cables" | "sheets";

export interface OfferRow {
  id: string;
  name: string;
  customer: string;
  status: OfferStatus;
  status_label: string;
  date: string;
}

export type OrderStatus = "open" | "running" | "done" | "cancelled";

export interface OrderRow {
  id: string;
  number: string;
  kind: "contract" | "time-and-material" | "change-order";
  kind_label: string;
  parent: string;
  customer: string;
  offer: string;
  plants: string;
  amount: number | null;
  date: string;
  status: OrderStatus;
  status_label: string;
}

export interface OffersOut {
  has_project: boolean;
  offers: OfferRow[];
  parties: [string, string][];
  plants: [string, string][];
  counted: [Counted, string][];
  orders: OrderRow[];
  order_statuses: [OrderStatus, string][];
}

export interface PositionIn {
  number: string;
  text: string;
  unit: string;
  plant: string | null;
  counted: boolean;
  quantity: number;
  what: Counted;
  count_plant: string | null;
  count_article: string;
  from_article: boolean;
  /** Rappen */
  price: number;
  article: string;
}

export interface PositionView extends PositionIn {
  quantity_used: number;
  price_used: number | null;
  amount: number;
  follows: boolean;
}

export interface Totals {
  net: number;
  discount: number;
  vat: number;
  gross: number;
}

export interface PositionDiff {
  index: number;
  stated_quantity: number;
  quantity_now: number;
  stated_price: number;
  price_now: number | null;
  delta: number;
}

export interface OfferView {
  id: string;
  number: string;
  version: number;
  date: string;
  valid_until: string;
  customer: string;
  discount: number;
  vat: number;
  status: OfferStatus;
  status_label: string;
  editable: boolean;
  positions: PositionView[];
  totals: Totals;
  diffs: PositionDiff[];
  diff_total: number;
  notes: string[];
  order: string | null;
}

export interface OfferIn {
  number: string;
  date: string;
  valid_until: string;
  customer: string | null;
  discount: number;
  vat: number;
  positions: PositionIn[];
}

/** Rappen as `1'234.50`. */
export function money(rappen: number): string {
  const sign = rappen < 0 ? "-" : "";
  const abs = Math.abs(Math.round(rappen));
  const whole = Math.floor(abs / 100)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, "'");
  return `${sign}${whole}.${String(abs % 100).padStart(2, "0")}`;
}

/** `1'234.50`, `85.-`, `85,5` as Rappen; null when it is no amount. */
export function parseMoney(text: string): number | null {
  const t = text.trim().replace(/^CHF\s*/i, "").replace(/\.-$/, "").replace(/['’\s]/g, "").replace(",", ".");
  if (!/^-?\d+(\.\d{0,2})?$/.test(t)) return null;
  return Math.round(Number(t) * 100);
}

/** Hundredths of a percent as `8.1`. */
export const percent = (rate: number) => String(rate / 100);

/** `8.1` or `8,1 %` as hundredths of a percent; null when it is no rate. */
export function parsePercent(text: string): number | null {
  const t = text.trim().replace(/%$/, "").trim().replace(",", ".");
  if (!/^\d+(\.\d{0,2})?$/.test(t)) return null;
  return Math.round(Number(t) * 100);
}

/** A quantity as typed: `2.5`, `2,5`. */
export function parseQuantity(text: string): number | null {
  const t = text.trim().replace(/['’\s]/g, "").replace(",", ".");
  return /^-?\d+(\.\d+)?$/.test(t) ? Number(t) : null;
}

export const emptyPosition = (): PositionIn => ({ number: "", text: "", unit: "St", plant: null, counted: false, quantity: 1, what: "devices", count_plant: null, count_article: "", from_article: false, price: 0, article: "" });

/** What a counted quantity counts, in German (`Geräte =L01, Artikel X`). */
export function countLabel(p: PositionIn, counted: [Counted, string][], plants: [string, string][]): string {
  const what = counted.find(([k]) => k === p.what)?.[1] ?? p.what;
  const plant = p.count_plant ? plants.find(([id]) => id === p.count_plant)?.[1] : "";
  return [what, plant, p.count_article && `Artikel ${p.count_article}`].filter(Boolean).join(", ");
}

/** What keeps a draft from being saved (German, one line); empty when it can be. */
export function offerProblem(o: OfferIn): string {
  if (!o.number.trim()) return "Die Offerte braucht eine Nummer.";
  if (!o.customer) return "Kunde wählen.";
  const i = o.positions.findIndex((p) => !p.text.trim() && !p.number.trim());
  if (i >= 0) return `Position ${i + 1}: Text oder Nummer angeben.`;
  const a = o.positions.findIndex((p) => p.from_article && !p.article.trim());
  if (a >= 0) return `Position ${a + 1}: Artikel für den Preis angeben.`;
  return "";
}

/** The head and positions of a view as the core takes them back. */
export const offerIn = (v: OfferView): OfferIn => ({
  number: v.number,
  date: v.date,
  valid_until: v.valid_until,
  customer: v.customer,
  discount: v.discount,
  vat: v.vat,
  positions: v.positions.map(({ quantity_used: _q, price_used: _p, amount: _a, follows: _f, ...p }) => p),
});
