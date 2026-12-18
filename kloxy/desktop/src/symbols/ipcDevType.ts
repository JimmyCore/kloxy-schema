// Calls of the device type editor in the symbol editor. Types match `kxcatalog::DeviceType` and the Serialize structs in
// `crates/kxcore/src/edit/devtype_edit.rs`; the Tauri side is in `src-tauri/src/cmds_catalog.rs`.

import { desktopClient } from "../desktopClient";

const invoke = desktopClient<{
  "DevTypeRow": DevTypeRow;
  "DeviceType": DeviceType;
  "TypeView": TypeView;
  "PartSymbol": PartSymbol;
}>();

export type Origin = "stored" | "estimated" | "data_sheet";

/** A connection of the device type; fields the editor does not show travel along unchanged. */
export interface DevConn {
  name: string;
  role?: string;
  group?: string;
  origin?: Origin;
  [k: string]: unknown;
}

export interface DevOption {
  key: string;
  label: string;
  connections: DevConn[];
  [k: string]: unknown;
}

/** Pin `pin` (from 0, in the symbol's order) shows connection `conn`. */
export interface PinMap {
  pin: number;
  conn: string;
  origin?: Origin;
}

export interface PartSymbol {
  symbol: string;
  main?: boolean;
  pins: PinMap[];
}

export interface Place { name: string; count: number }
export interface Mount { carriers: string[]; place: string }
export interface Plug { name: string; typ: string; poles: number; coding?: string; mate?: string }
export interface Slot { name: string; takes?: string[] }
export interface BusAmount { bus: string; ma: number }

export interface DeviceType {
  places?: Place[];
  mounts_on?: Mount;
  plugs?: Plug[];
  slots?: Slot[];
  budgets?: BusAmount[];
  bus_load?: BusAmount[];
  card_kind?: string;
  id: string;
  version: number;
  maker: string;
  typ: string;
  name?: string;
  connections: DevConn[];
  options?: DevOption[];
  parts?: PartSymbol[];
  [k: string]: unknown;
}

export interface DevTypeRow {
  id: string;
  maker: string;
  typ: string;
  name: string;
  connections: number;
  parts: number;
  version: number;
}

export interface PartView {
  symbol: string;
  name: string;
  found: boolean;
  pins: string[];
}

export interface TypeView {
  parts: PartView[];
  findings: string[];
  roles: { key: string; label: string }[];
}

export const devType = {
  list: () => invoke("devtype_list", { dir: null }),
  load: (id: string) => invoke("devtype_load", { dir: null, id }),
  /** A new, unsaved type: id from maker and type */
  create: (maker: string, typ: string, name: string) => invoke("devtype_new", { maker, typ, name }),
  /** A new, unsaved draft type from an article of the catalog (id or type): its terminal picture, all estimated */
  fromArticle: (article: string) => invoke("devtype_from_article", { article }),
  /** Part symbols with their library pins and the completeness check of the type as it is being edited */
  view: (deviceType: DeviceType, library: string | null) => invoke("devtype_view", { deviceType, library }),
  /** A part for a library symbol, pins matched by name (estimated) */
  addPart: (deviceType: DeviceType, symbol: string, library: string | null) => invoke("devtype_add_part", { deviceType, symbol, library }),
  /** Saves; `created` for a new type, else against the loaded version. Gives the new version. */
  save: (deviceType: DeviceType, created: boolean) => invoke("devtype_save", { dir: null, deviceType, created }),
};
