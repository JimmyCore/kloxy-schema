// The parts of the ribbon buttons per workspace. In front come the symbols of the roles of the company standard (`roles`,
// the same terminal as the terminal tool and the field feeder), behind them ids of the basic symbols; if a symbol is
// missing in the library, placing reports the error.

export interface Part {
  id: string;
  label: string;
  /** Symbol ids after the roles */
  variants: string[];
  /** Roles of the company standard (`kxsdk::roles`): their symbols come first, that of the first role is the default */
  roles?: string[];
  /** Special case terminals: the main click puts terminals on wires (strip as last time) */
  terminal?: boolean;
}

const ELEKTRO: Part[] = [
  { id: "sicherung", label: "Sicherung", roles: ["sicherung"], variants: ["ETF001", "ETF002", "ETF003", "ETF004"] },
  { id: "ls", label: "LS", roles: ["ls.1l", "ls.1ln", "ls.3l"], variants: ["ETF005", "ETF006", "ETF007", "ETF008", "ETF009"] },
  { id: "fi", label: "FI", variants: ["ETF012", "ETF013", "ETF010", "ETF011"] },
  { id: "motorschutz", label: "Motorschutz", roles: ["motorschutz", "trennschalter"], variants: ["ETQ007", "ETF033", "ETQ001", "ETQ002", "ETQ003"] },
  { id: "schuetz", label: "Schütz", roles: ["schuetz", "hilfsschuetz"], variants: ["ETK001", "ETK003", "ETK002", "ET1007"] },
  { id: "relais", label: "Relais", roles: ["relais"], variants: ["ETK004", "ETK005", "ETK006", "ETK009", "ETK012", "ETK010", "ETK011"] },
  { id: "motor", label: "Motor", roles: ["motor.3ph"], variants: ["ETM005", "ETM019", "ETM006", "ETM001", "ETM003", "ETM002"] },
  { id: "klemme", label: "Klemme", roles: ["klemme.erste", "klemme.folgende", "klemme.n", "klemme.pe", "klemme.trenn", "klemme.sicherung"], variants: ["ETX001", "ETX003", "ETX004", "ETX064", "ETX024"], terminal: true },
  { id: "kontakt", label: "Kontakt", roles: ["schliesser", "oeffner", "umschalter", "hauptkontakt", "hilfskontakt.ueberstrom"], variants: ["ET1001", "ET1002", "ET1003"] },
  { id: "schalter", label: "Schalter", roles: ["taster", "taster.oeffner"], variants: ["ETS001", "ETS003", "ETS005", "ETS007", "ETS009"] },
  { id: "lampe", label: "Lampe", roles: ["leuchte"], variants: ["ETH001", "ETH002", "ETH009", "ETH014"] },
  { id: "netzgeraet", label: "Netzgerät", roles: ["netzgeraet"], variants: ["ETT017", "ETT016", "ETT001", "ETT002"] },
];

const PRINZIP: Part[] = [
  { id: "ventilator", label: "Ventilator", roles: ["prinzip.ventilator"], variants: ["KTL001", "KTL002", "KTL003"] },
  { id: "pumpe", label: "Pumpe", roles: ["prinzip.pumpe"], variants: ["KTM003", "KTM001"] },
  { id: "klappe", label: "Klappe", roles: ["prinzip.luftklappe"], variants: ["KTZ001", "KTZ002", "KTZ003", "KTZ004"] },
  { id: "ventil", label: "Ventil", roles: ["prinzip.absperr", "prinzip.regelventil2", "prinzip.dreiweg", "prinzip.rueckschlag", "prinzip.strangregulier"], variants: ["KTY001", "KTY002", "KTY003", "KTY004", "KTY005", "KTY006", "KTY007"] },
  { id: "antrieb", label: "Antrieb", variants: ["KTX001", "KTX003", "KTX005", "KTX007", "KTX009"] },
  { id: "fuehler", label: "Fühler", roles: ["prinzip.temperatur", "prinzip.feuchte", "prinzip.druck"], variants: ["KTB002", "KTB001", "KTB004", "KTB003", "KTB006", "KTB007", "KTB008", "KTB009"] },
  { id: "erhitzer", label: "Erhitzer", roles: ["prinzip.lufterhitzer"], variants: ["KTE001", "KTE002"] },
  { id: "kuehler", label: "Kühler", roles: ["prinzip.luftkuehler"], variants: ["KTE003"] },
  { id: "filter", label: "Filter", roles: ["prinzip.luftfilter"], variants: ["KTE008", "KTE009", "KTE010"] },
  { id: "befeuchter", label: "Befeuchter", variants: ["KTE004", "KTE005", "KTE006", "KTE007"] },
  { id: "tauscher", label: "Tauscher", roles: ["prinzip.waermetauscher", "prinzip.wrg"], variants: ["KTD008", "KTD006", "KTD007"] },
  { id: "kessel", label: "Kessel", roles: ["prinzip.heizkessel", "prinzip.speicher", "prinzip.pufferspeicher"], variants: ["KTD003", "KTD004", "KTD005", "KTD001", "KTD002"] },
];

const SPS: Part[] = ELEKTRO.filter((p) => ["sicherung", "klemme", "relais", "kontakt", "lampe", "netzgeraet"].includes(p.id));

export const PART_SETS: Record<string, Part[]> = { elektro: ELEKTRO, prinzip: PRINZIP, sps: SPS };

/** Symbol per role after the company standard (key → id), fetched from the core; empty until loaded. */
let roleIds: Record<string, string> = {};

/** The variants of a part: first the symbols of its roles, then the others, without duplicates. */
export function variantsOf(p: Part): string[] {
  const out: string[] = [];
  for (const id of [...(p.roles ?? []).map((r) => roleIds[r]).filter(Boolean), ...p.variants]) {
    if (!out.some((o) => o.toUpperCase() === id.toUpperCase())) out.push(id);
  }
  return out;
}

/** Set the symbol per role (fetched from the core together with the symbol names). */
export function setRoleIds(ids: Record<string, string>) {
  roleIds = ids;
}
