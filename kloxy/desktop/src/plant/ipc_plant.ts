// Befehle an den Kern für SPS-E/A und Prinzipschema (Tauri, `src-tauri/src/cmds_plant.rs`). Gelesen wird hier nur;
// geändert wird über `execKernel("io.*" | "pr.*", arg)`.

import { desktopClient } from "../desktopClient";

const invoke = desktopClient<{
  "IoOverview": IoOverview;
  "CatalogOverview": CatalogOverview;
  "Choices": { choices: AggregateChoice[]; from_catalog: boolean };
  "AggregateDefaults": AggregateDefaults;
  "ReconFinding": ReconFinding;
  "MediumInfo": MediumInfo;
  "DpInfo": DpInfo;
}>();

export type ChannelKind = "DI" | "DO" | "AI" | "AO";

export interface ChannelInfo {
  pin: string;
  kind: ChannelKind;
  /** hängt etwas daran */
  used: boolean;
  /** Kennzeichen der angeschlossenen Geräte, leer wenn frei oder nur an einer Klemme */
  device: string;
}

export interface KindCount {
  kind: ChannelKind;
  used: number;
  total: number;
}

export interface ControllerInfo {
  tag: string;
  name: string;
  page: number;
  /** passt zu einem Muster der Steuergeräte */
  matched: boolean;
  counts: KindCount[];
  channels: ChannelInfo[];
}

export interface IoOverview {
  controllers: ControllerInfo[];
  /** die geltenden Muster */
  patterns: string[];
  /** die eigenen Muster der Projektdatei (leer: es gelten die Vorgaben) */
  own: string[];
}

export interface ParamDef {
  key: string;
  label: string;
  unit?: string;
  default?: string | null;
  choices?: string[];
}

export type CatStatus = "draft" | "released" | "deprecated";

interface CatMeta {
  id: string;
  version: number;
  status: CatStatus;
  changed_at: string;
  changed_by: string;
  successor?: string | null;
}

export interface DatapointTemplate {
  function: "A" | "B" | "R" | "S" | "X" | "Y";
  channel: "DI" | "DO" | "AI" | "AO" | "BUS";
  text: string;
  required: boolean;
}

export interface AggregateType extends CatMeta {
  code: string;
  name: string;
  trades: string[];
  category?: string;
  symbol?: string | null;
  params: ParamDef[];
  datapoints: DatapointTemplate[];
  note?: string;
}

export interface Product extends CatMeta {
  maker: string;
  typ: string;
  aggregate_type: string;
  article_no?: string;
  supplier?: string;
  price?: number | null;
  etim?: string;
  datasheet?: string;
  data: Record<string, string>;
}

export interface CatalogOverview {
  dir: string;
  exists: boolean;
  offline: string | null;
  types: AggregateType[];
  products: Product[];
  problems: string[];
}

export interface AggregateChoice {
  code: string;
  name: string;
  type_id: string | null;
  version: number;
  params: ParamDef[];
  symbol: string | null;
}

export interface AggregateDefaults {
  anl: string;
  num: string;
  name: string;
  columns: number;
}

export interface ReconAction {
  label: string;
  arg: string;
  primary: boolean;
}

export interface ReconFinding {
  anl: string;
  tag: string;
  aggregate: number | null;
  severity: "warnung" | "hinweis";
  kind: string;
  text: string;
  pages: number[];
  actions: ReconAction[];
}

export interface MediumInfo {
  index: number;
  name: string;
  short: string;
  group: string;
  /** #RRGGBB */
  color: string;
  size: number;
  dash: string;
}

export interface DpInfo {
  symbol: number | null;
  page: number;
  aks: string | null;
  shown: boolean;
  targets: [string, string][];
}

export const plant = {
  ioOverview: () => invoke("io_overview"),
  catalog: (dir?: string) => invoke("pr_catalog", { dirArg: dir ?? null }),
  choices: (dir?: string) => invoke("pr_choices", { dirArg: dir ?? null }),
  defaults: (page: number, code: string, name: string) => invoke("pr_defaults", { page, code, name }),
  findings: (dir?: string) => invoke("pr_findings", { dirArg: dir ?? null }),
  media: () => invoke("pr_media"),
  datapointInfo: () => invoke("pr_datapoint_info"),
};
