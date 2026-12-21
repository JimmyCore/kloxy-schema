// Logic of the PLC tabs without React or DOM: the argument strings of the `plc.*` commands, card search, channel
// assignment, and the filters of the catalog, data point, assignment and finding lists.

import type { ChannelView, DemandView, Finding, ModuleSummary, ModuleType, ModuleView, PlcSelection, SettingView, StationView } from "./ipc";
import type { Payload } from "./drag";

/** Value for `key=value;…`: semicolons and line breaks would break the list. */
export const argVal = (s: string) => s.replace(/[;\n\r]/g, " ").trim();

/** The element a drag ended on, as far as its `data-*` attributes tell. */
export interface DropTarget {
  /** `data-plc-drop`: slot, station or channel */
  drop?: string;
  station?: string;
  slot?: string;
  channel?: string;
}

/** Command and argument for dropping a module on a slot or station, or a data point on a channel. */
export function dropCommand(p: Payload, t: DropTarget): { cmd: string; arg: string } {
  const st = t.station ?? "";
  if (p.kind === "module") {
    const slot = t.drop === "slot" ? `;steckplatz=${t.slot}` : "";
    return { cmd: "plc.module", arg: `aktion=stecken;station=${st}${slot};typ=${argVal(p.typ)}` };
  }
  return { cmd: "plc.assign", arg: `station=${st};steckplatz=${t.slot};kanal=${argVal(t.channel ?? "")};dp=${argVal(p.dp)}` };
}

/** Argument for hanging a station, card overview or channel box on the pointer. */
export function placeArg(stationId: number, slot?: number, channel?: string): string {
  return `station=${stationId}${slot != null ? `;steckplatz=${slot}` : ""}${channel ? `;kanal=${argVal(channel)}` : ""}`;
}

/** Argument for the channel setting of one channel (the jumper position). */
export function configArg(stationId: number, slot: number, channel: string, setting: string): string {
  return `station=${stationId};steckplatz=${slot};kanal=${channel};stellung=${argVal(setting)}`;
}

/** Argument for one setting of a module. */
export function settingArg(stationId: number, slot: number, key: string, value: string): string {
  return `station=${stationId};steckplatz=${slot};name=${argVal(key)};wert=${argVal(value)}`;
}

/** Argument for changing one field of a channel assignment. */
export function fieldArg(stationId: number, slot: number, channel: string, field: string, value: string): string {
  return `aktion=aendern;station=${stationId};steckplatz=${slot};kanal=${argVal(channel)};feld=${field};wert=${argVal(value)}`;
}

/** Argument for putting an inserted module into a station. */
export function insertArg(stationId: number, typ: string): string {
  return `aktion=stecken;station=${stationId};typ=${argVal(typ)}`;
}

// ------------------------------------------------------------------ Card search (Steuerung)

const PLACEABLE = new Set(["cpu", "ea", "komm", "speicher", "rio"]);
/** Most hits the card search shows. */
export const CARD_HITS = 12;

/** Catalog hits the card search offers: only things that can be plugged or placed, the first twelve. */
export function cardHits(hits: ModuleSummary[]): ModuleSummary[] {
  return hits.filter((m) => PLACEABLE.has(m.kind)).slice(0, CARD_HITS);
}

/** The station a card goes into: the selected one, else the first (E-Line remote I/O never takes cards). */
export function cardStation(stations: StationView[], sel: number | null): StationView | undefined {
  return stations.find((s) => s.id === sel && !s.rio) ?? stations.find((s) => !s.rio);
}

/** Argument for taking a card: CPUs and remote I/O make a new PLC, other cards go into the station. */
export function cardArg(m: Pick<ModuleSummary, "typ" | "kind">, station: { id: number } | undefined): string {
  return `typ=${argVal(m.typ)}${station && m.kind !== "rio" && m.kind !== "cpu" ? `;station=${station.id}` : ""}`;
}

/** Highlighted hit after an arrow key (stays in the list); other keys leave it. */
export function moveHit(hi: number, key: string, count: number): number {
  if (key === "ArrowDown") return Math.min(hi + 1, count - 1);
  if (key === "ArrowUp") return Math.max(hi - 1, 0);
  return hi;
}

/** What a hit is, shown at the end of its row. */
export function hitBadge(kind: ModuleSummary["kind"]): string {
  return kind === "rio" ? "E-Line" : kind === "cpu" ? "SPS" : "";
}

// ------------------------------------------------------------------ Stations, cards and channels

/** Channels of a card in use: assigned, or with a box drawn. */
export function usedChannels(m: Pick<ModuleView, "channels">): number {
  return m.channels.filter((c) => c.uses.length > 0 || c.drawn).length;
}

/** A card is shown open when toggled open; while a channel box is selected all cards are open and toggling closes. */
export function cardOpen(hasBox: boolean, toggled: boolean): boolean {
  return hasBox ? !toggled : toggled;
}

/** Tooltip of a channel: kind, terminals, address and the text of its use. */
export function channelTitle(c: ChannelView): string {
  const terms = c.terminals.map((t) => t.id).join(", ");
  const u = c.uses[0];
  return `${c.kind}, Klemme ${terms || "?"}${c.address != null ? `, Adresse ${c.address}` : ""}${u?.text ? `\n${u.text}` : ""}`;
}

/** What a channel row is when a channel box is selected: the channel of the box itself, and whether a click assigns it
 * (the shape fits, it is free and not the current one). */
export function channelRole(c: ChannelView, station: number, slot: number, box: PlcSelection | null): { current: boolean; fits: boolean; take: boolean } {
  const current = !!box && box.station === station && box.slot === slot && box.channel === c.name;
  const fits = !!box && box.choices.some((x) => x.fits && x.station === station && x.slot === slot && x.channel === c.name);
  return { current, fits, take: !!box && fits && !current && !c.drawn };
}

/** Argument for assigning a channel to the selected box. */
export function linkArg(stationId: number, slot: number, channel: string, target: string): string {
  return `station=${stationId};steckplatz=${slot};kanal=${argVal(channel)};ziel=${target}`;
}

/** A required setting without value and default is missing. */
export const settingMissing = (x: Pick<SettingView, "required" | "value" | "default">) => x.required && !x.value && !x.default;

/** Terminal list of a communication port without the unconnected ones, ids without the `X1.` prefix. */
export function portTerminals(p: { terminals: { id: string; label: string }[] }): string {
  return p.terminals
    .filter((t) => t.label !== "nc")
    .map((t) => `${t.id.replace(/^X\d\./, "")} ${t.label}`)
    .join(", ");
}

/** Counters of the footer, tooltip of the station header. */
export const usageTitle = (st: Pick<StationView, "usage">) => st.usage.map(([c, u, k]) => `${c} ${u}/${k}`).join(", ");

// ------------------------------------------------------------------ Catalog

/** Card kinds that go into a slot of a station. */
const SLOTTED = new Set(["ea", "komm", "speicher"]);
export const isSlotted = (kind: string) => SLOTTED.has(kind);

/** The catalog shows only modules for a slot when it is narrowed to a station family. */
export function catalogHits(hits: ModuleSummary[], family: string | undefined): ModuleSummary[] {
  return family ? hits.filter((m) => isSlotted(m.kind)) : hits;
}

/** The family the catalog narrows to: that of the selected station (not for remote I/O), when the fit switch is on. */
export function catalogFamily(fit: boolean, station: Pick<StationView, "rio" | "family"> | null): string | undefined {
  return fit && station && !station.rio ? station.family : undefined;
}

/** Detail line "Quelle: doc rev (date), S. page, title" of a module. */
export function sourceLine(m: Pick<ModuleType, "maker" | "source">): string {
  const src = m.source;
  return `${m.maker}. Quelle: ${src.doc} ${src.rev} ${src.date && `(${src.date})`}${src.page && `, S. ${src.page}`}${src.title && `, ${src.title}`}`;
}

// ------------------------------------------------------------------ Data points

/** Data points that match the filter text (any part of the point, device, text or class) and, optionally, are still open. */
export function filterDemands(demands: DemandView[], q: string, onlyOpen: boolean): DemandView[] {
  const n = q.trim().toLowerCase();
  return demands.filter((d) => (!onlyOpen || !d.placed) && (!n || `${d.dp} ${d.device} ${d.text} ${d.class}`.toLowerCase().includes(n)));
}

/** Data points without a channel. */
export const openDemands = (demands: DemandView[]) => demands.filter((d) => !d.placed).length;

/** Argument for assigning all open data points to the free channels of a station. */
/** `free`: channels kept free on every card; empty: the setting "Freie Kanäle je Karte" applies. */
export const autoArg = (stationId: number, free: string) => `station=${stationId}${argVal(free) ? `;frei=${argVal(free)}` : ""}`;

// ------------------------------------------------------------------ Assignment table

/** One channel of one card with where it sits. */
export interface AssignRow {
  st: StationView;
  slot: number;
  m: ModuleView;
  c: ChannelView;
}

/** All channels of all cards, in station and slot order. */
export function assignRows(stations: StationView[]): AssignRow[] {
  const out: AssignRow[] = [];
  for (const st of stations) for (const s of st.slots) if (s.module) for (const c of s.module.channels) out.push({ st, slot: s.slot, m: s.module, c });
  return out;
}

/** Key of a card in the card filter and of its open state: `station:slot`. */
export const cardKey = (r: Pick<AssignRow, "st" | "slot">) => `${r.st.id}:${r.slot}`;

/** Rows for the filter text, one card (`""`: all) and "only assigned". */
export function filterAssign(all: AssignRow[], q: string, card: string, onlyUsed: boolean): AssignRow[] {
  const n = q.trim().toLowerCase();
  return all.filter((r) => {
    const u = r.c.uses[0];
    if (card && card !== cardKey(r)) return false;
    if (onlyUsed && !u) return false;
    return !n || `${r.m.tag} ${r.m.info.typ} ${r.c.name} ${r.c.kind} ${u?.dp ?? ""} ${u?.device ?? ""} ${u?.text ?? ""}`.toLowerCase().includes(n);
  });
}

/** The first row of every card (for the card choice). */
export const firstOfCards = (all: AssignRow[]) => all.filter((r, i) => i === 0 || all[i - 1].m !== r.m);

/** Channels with a data point. */
export const assignedCount = (all: AssignRow[]) => all.filter((r) => r.c.uses.length).length;

/** Row index in a column after a key in an editable cell: Up goes back, Down and Enter forward, Shift+Enter back. */
export function nextCell(i: number, key: string, shift: boolean): number {
  return i + (key === "ArrowUp" || (key === "Enter" && shift) ? -1 : 1);
}

// ------------------------------------------------------------------ Findings

/** Findings to show: hints only on request. */
export const visibleFindings = (list: Finding[], hints: boolean) => list.filter((f) => hints || f.severity !== "hinweis");

/** Station tag by id, empty when unknown. */
export const stationTag = (stations: Pick<StationView, "id" | "tag">[], id: number | null) => stations.find((s) => s.id === id)?.tag ?? "";

/** Open cards after a click on a finding: the finding's card is opened. */
export function openForFinding(open: Set<string>, f: Pick<Finding, "station" | "slot">): Set<string> {
  const n = new Set(open);
  if (f.station != null && f.slot != null) n.add(`${f.station}:${f.slot}`);
  return n;
}
