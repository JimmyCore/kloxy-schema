// PLC hardware (core: kxcore::plc, data: kxplc). Read through these commands, change through execKernel("plc.*", arg).

import { invoke } from "@tauri-apps/api/core";

export type IoClass = "DI" | "DO" | "AI" | "AO";
export type Severity = "fehler" | "warnung" | "hinweis";
export type ModuleKind = "cpu" | "traeger" | "ea" | "rio" | "komm" | "speicher";

export interface ModuleSummary {
  typ: string;
  title: string;
  family: string;
  kind: ModuleKind;
  summary: string;
  lifecycle: string;
  checked: boolean;
  incomplete: string;
  source: string;
  url: string;
  slots: number;
}

export interface TermView {
  id: string;
  label: string;
  role: string;
}

export interface UseView {
  dp: string;
  device: string;
  class: IoClass | null;
  signal: string | null;
  text: string;
}

export interface ChannelView {
  name: string;
  kind: string;
  address: number | null;
  terminals: TermView[];
  reference: string[];
  signals: [string, string][];
  config: "fest" | "bruecke" | "dip" | "software";
  options: { key: string; signals: string[]; detail: string }[];
  setting: string | null;
  manual: boolean;
  uses: UseView[];
  state: Severity | null;
  /** where the channel box is drawn ("12.3"), empty: not drawn */
  drawn: string;
}

export interface SettingView {
  key: string;
  label: string;
  kind: "schalter" | "bruecke" | "dip" | "drehschalter" | "software" | "fest";
  values: string[];
  range: [number, number] | null;
  value: string | null;
  default: string | null;
  required: boolean;
  note: string;
}

export interface PortView {
  name: string;
  protocol: string;
  logical: string | null;
  terminals: TermView[];
}

export interface ModuleView {
  info: ModuleSummary;
  tag: string;
  channels: ChannelView[];
  bus_5v: number | null;
  bus_vplus: number | null;
  notes: string[];
  connector: string;
  settings: SettingView[];
  ports: PortView[];
  /** where the card overview is drawn, empty: not drawn */
  drawn: string;
}

export interface SlotView {
  slot: number;
  base: number | null;
  unit: string;
  module: ModuleView | null;
  state: Severity | null;
}

export interface StationView {
  id: number;
  tag: string;
  name: string;
  family: string;
  family_name: string;
  head: ModuleSummary;
  holders: string[];
  bus_addr: number | null;
  rio: boolean;
  provisional: boolean;
  slots: SlotView[];
  usage: [IoClass, number, number][];
  state: Severity | null;
  drawn: string;
}

export interface Fix {
  label: string;
  command: string;
  arg: string;
}

export interface Finding {
  code: string;
  severity: Severity;
  message: string;
  station: number | null;
  slot: number | null;
  channel: string | null;
  dp: string | null;
  source: string;
  fix: Fix | null;
}

export interface DemandView {
  dp: string;
  device: string;
  class: IoClass;
  signal: string | null;
  text: string;
  placed: string | null;
}

/** A channel to choose for a channel box (double click on the box). */
export interface ChannelChoice {
  station: number;
  slot: number;
  card: string;
  typ: string;
  channel: string;
  kind: string;
  terminals: string;
  address: number | null;
  dp: string;
  /** where the channel is drawn already, empty: free */
  drawn: string;
  /** the shape of the box fits (otherwise it is swapped) */
  fits: boolean;
  current: boolean;
}

/** The selected PLC symbol in the sheet. */
export interface PlcSelection {
  role: "station" | "karte" | "kanal";
  page: number;
  tag: string;
  channel: string;
  station: number | null;
  slot: number | null;
  /** the channel box sits in the place of its channel on the card overview */
  linked: boolean;
  shape: string;
  /** channel box: all channels of all cards */
  choices: ChannelChoice[];
}

export interface PlcOverview {
  stations: StationView[];
  findings: Finding[];
  demands: DemandView[];
  families: [string, string][];
  errors: number;
  warnings: number;
  selected: PlcSelection | null;
  /** drawn stations and cards without PLC data */
  orphans: number;
  /** principle sheets with PLC symbols (no devices there) */
  on_principle: number[];
  /** channel boxes in the schematic without a channel */
  loose: { sym: number; page: number; lage: string; card: boolean; tag: string; typ: string; why: string }[];
  /** PLC read from card sheets: device, signal and jumper are not in the drawing */
  native: boolean;
}

export interface TerminalDef {
  id: string;
  label: string;
}

export interface ChannelDef {
  name: string;
  kind: string;
  index: number;
  terminals: { terminal: string; role: string }[];
  reference: string[];
  signals: string[];
  config: string;
  options: { key: string; signals: string[] }[];
  manual: boolean;
}

export interface ModuleType {
  typ: string;
  maker: string;
  family: string;
  kind: ModuleKind;
  title: string;
  lifecycle: unknown;
  successor: string;
  source: { doc: string; rev: string; date: string; title: string; url: string; page: string };
  review: unknown;
  connector: string;
  terminals: TerminalDef[];
  channels: ChannelDef[];
  bus_5v: number | null;
  bus_vplus: number | null;
  watchdog: string;
  slots: number;
  incomplete: string;
  notes: string[];
}

export interface CatalogQuery {
  query: string;
  family?: string;
  kind?: ModuleKind;
  class?: IoClass;
  signal?: string;
  withOld?: boolean;
}

export const plc = {
  overview: () => invoke<PlcOverview>("plc_overview"),
  catalog: (q: CatalogQuery) => invoke<ModuleSummary[]>("plc_catalog", { query: q.query, family: q.family ?? null, kind: q.kind ?? null, class: q.class ?? null, signal: q.signal ?? null, withOld: q.withOld ?? false }),
  module: (typ: string) => invoke<ModuleType | null>("plc_module", { typ }),
};

export { argVal } from "./plcLogic";
