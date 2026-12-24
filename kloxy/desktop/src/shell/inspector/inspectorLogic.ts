// Logic of the inspector without React or DOM: number formatting and parsing of the input boxes, the argument strings
// of the change commands, and the derived texts and flags of the sections.

import type { DevDetail, InspectDetail, PageProps, StrokeDetail, ViewsDetail } from "../../plant/ipc_structure";

// ---------------------------------------------------------------- numbers

/** Rounds to `decimals` places and drops trailing zeros ("-0" becomes "0"). */
export const fmt = (v: number, decimals: number) => {
  const s = (Math.round(v * 10 ** decimals) / 10 ** decimals).toFixed(decimals);
  return (s.includes(".") ? s.replace(/0+$/, "").replace(/\.$/, "") : s).replace(/^-0$/, "0");
};

export const clamp = (v: number, min: number, max: number) => Math.min(max, Math.max(min, v));

/** Text shown in a number box: empty for mixed values. */
export const shownNumber = (value: number, decimals: number, mixed?: boolean) => (mixed ? "" : fmt(value, decimals));

/** Value to commit for typed text, or null when it is not a number or equals the shown value (the box then resets). */
export function parseNumberInput(text: string, decimals: number, min: number, max: number, shown: string): number | null {
  const v = parseFloat(text.trim().replace(",", "."));
  return Number.isFinite(v) && fmt(v, decimals) !== shown ? clamp(v, min, max) : null;
}

/** Start value of a label drag (a non-finite value counts as 0). */
export const dragStart = (value: number) => (Number.isFinite(value) ? value : 0);

/** Value while dragging the label by `dx` pixels (shift = 10 times faster). */
export const dragValue = (start: number, dx: number, step: number, shift: boolean, min: number, max: number) => clamp(start + dx * step * (shift ? 10 : 1), min, max);

// ---------------------------------------------------------------- command arguments

/** Selection signature (`obj=<ids>;seite=N`): the core rejects the command when the selection has changed since. */
export const selSig = (d: { page: number; sel: number[] }) => `obj=${[...d.sel].sort((a, b) => a - b).join(",")};seite=${d.page}`;

/** Argument of `obj.text`: object and page, then the new text after a line break. */
export const textArg = (obj: number, page: number, text: string) => `${obj};seite=${page}\n${text}`;

/** Argument of `obj.style` for the whole selection. */
export const styleArg = (d: { page: number; sel: number[] }, attr: string, value: string | number) => `${selSig(d)};attr=${attr};wert=${value}`;

/** Argument of `obj.size` for one object (width or height). */
export const sizeArg = (obj: number, page: number, key: "b" | "h", v: number) => `obj=${obj};seite=${page};${key}=${fmt(v, 4)}`;

type Placed = Pick<InspectDetail, "page" | "sel" | "bbox" | "point">;

/** Position shown in the boxes: a point's own position, else the outline's corner. */
export function positionOf(d: Pick<InspectDetail, "bbox" | "point">): { x: number; y: number } {
  const p = d.point;
  const bb = d.bbox;
  return { x: p ? p[0] : bb ? bb[0] : 0, y: p ? p[1] : bb ? bb[1] : 0 };
}

/** Argument of `obj.pos` for a new X and/or Y. The command sets the outline's lower left corner; for a point its centre counts. */
export function positionArg(d: Placed, nx?: number, ny?: number): string | null {
  const bb = d.bbox;
  if (!bb) return null;
  const ox = d.point ? bb[0] - d.point[0] : 0;
  const oy = d.point ? bb[1] - d.point[1] : 0;
  const parts = [nx !== undefined ? `x=${fmt(nx + ox, 4)}` : "", ny !== undefined ? `y=${fmt(ny + oy, 4)}` : ""].filter(Boolean);
  return [selSig(d), ...parts].join(";");
}

// ---------------------------------------------------------------- device section

const MONO_FIELDS = ["Kennzeichen", "Ort", "Verweislage"];

export const isMonoField = (label: string) => MONO_FIELDS.includes(label);

/** Hint of a device field. */
export const fieldTip = (label: string) => (label === "Kennzeichen" ? "z. B. -K1" : label === "Ort" ? "z. B. +E2" : undefined);

/** Text of a device field in its box: the tag is one line, the others keep their line breaks. */
export const fieldValue = (label: string, text: string) => text.replace(/\n/g, label === "Kennzeichen" ? " " : "\n");

/** Label of the coil row. */
export const coilText = (coil: NonNullable<DevDetail["coil"]>) => ("Ok" in coil ? coil.Ok : "keine");

/** Connections two per row: first index, row label ("1, 2" or "1" for a last single one) and the pins of the row. */
export function pinRows(pins: DevDetail["pins"]): { first: number; label: string; pins: DevDetail["pins"] }[] {
  const rows: { first: number; label: string; pins: DevDetail["pins"] }[] = [];
  for (let i = 0; i < pins.length; i += 2) rows.push({ first: i, label: i + 1 < pins.length ? `${i + 1}, ${i + 2}` : `${i + 1}`, pins: pins.slice(i, i + 2) });
  return rows;
}

// ---------------------------------------------------------------- appearance section

/** Fill modes: none, white, colour. */
export const FILL_MODES = [["Keine", 0], ["Weiss", 8], ["Farbe", 1]] as const;

/** True when the fill is a colour (not none, not white, not mixed). */
export const fillIsColor = (fkind: StrokeDetail["fkind"]) => fkind !== null && fkind !== 0 && fkind !== 8;

/** Whether a fill mode is the active one; the colour mode covers every kind except none and white. */
export const fillModeOn = (mode: number, fkind: StrokeDetail["fkind"]) => (mode === 1 ? fillIsColor(fkind) : fkind === mode);

/** True when the line type is set but is not one of the palette's dashes. */
export const isCustomDash = (lkind: string | null, dashes: [string, string][]) => lkind !== null && !dashes.some((x) => x[0] === lkind);

// ---------------------------------------------------------------- header

/** Header title: the selection's own title, else the count of objects. */
export const headTitle = (title: string | undefined, units: number) => title ?? `${units} ${units === 1 ? "Objekt" : "Objekte"}`;

/** Second header line: the parts of the sub title and the sheet. */
export const headSub = (sub: string | undefined, page: number) => [...(sub ?? "").split(",").map((s) => s.trim()), `Blatt ${page}`].filter(Boolean).join(", ");

/** Plant and place of a sheet ("=A1 +E2"). */
export const sheetWhere = (props: Pick<PageProps, "anl" | "ort"> | null) => (props ? [props.anl && `=${props.anl}`, props.ort && `+${props.ort}`].filter(Boolean).join(" ") : "");

/** Line of the sheet bar: title and where, separated by a comma. */
export const sheetLine = (title: string, where: string) => [title, where].filter(Boolean).join(", ");

// ---------------------------------------------------------------- views of a device

const bareTag = (tag: string) => tag.trim().replace(/^-+/, "").toUpperCase();

/** The device a tag typed at a part symbol names, from the devices it can be linked to; none for other fields, main
 * symbols and tags of no such device (then the text is set as typed). */
/** What a connection of a device is, for its tip: role, the option that brings it, whether the type knows it. */
export function connTip(c: ViewsDetail["conns"][number]): string {
  const parts = [`Anschluss ${c.name}`];
  if (c.role) parts.push(c.role);
  if (c.option) parts.push(`Option ${c.option}`);
  if (c.drawn_only) parts.push("nicht im Gerätetyp");
  if (c.estimated) parts.push("geschätzt");
  return parts.join(", ");
}

export function linkTarget(v: ViewsDetail | null | undefined, label: string, typed: string): string | null {
  if (label !== "Kennzeichen" || !v?.part || !typed.trim()) return null;
  return v.offer.find((t) => bareTag(t) === bareTag(typed)) ?? null;
}

/** Keep the last available page when an edit removes rows. */
export function inspectorPage(count: number, page: number) {
  const size = 24;
  const last = Math.max(0, Math.ceil(count / size) - 1);
  const index = clamp(page, 0, last);
  return { index, last, start: index * size, end: Math.min(count, (index + 1) * size) };
}

/** Only the current inspector payload is visible. Keep assistive navigation short on large selections. */
export function selectionSummary(d: Pick<InspectDetail, "sel" | "wire">, connections: ViewsDetail["conns"]) {
  const limit = 16;
  const lines = ["Objekte: " + d.sel.slice(0, limit).join(", ")];
  if (d.sel.length > limit) lines.push("Weitere Objekte: " + (d.sel.length - limit));
  if (d.wire) lines.push("Leitungen: " + d.wire.runs + ", Segmente: " + d.wire.segments);
  for (const c of connections.slice(0, limit)) {
    const pages = c.at.slice(0, 4).map(a => a.page).join(", ");
    const location = pages ? "Blatt " + pages + (c.at.length > 4 ? " …" : "") : "nicht gezeichnet";
    lines.push(c.name.slice(0, 80) + (c.estimated ? " (geschätzt)" : "") + " · " + location);
  }
  if (connections.length > limit) lines.push("Weitere Anschlüsse: " + (connections.length - limit));
  return lines;
}
