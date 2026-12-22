export type Fact =
  | { field: "supply"; millivolts: number; current: "ac" | "dc" | "ac_dc" }
  | { field: "protocol"; name: string }
  | { field: "endpoint"; kind: "lead" | "terminal" | "pin" | "port"; name: string; role: string; function: string }
  | { field: "signal"; function: string; code: string }
  | { field: "scaling"; function: string; low: number; high: number; unit: string };

export interface Observation {
  variant: { maker: string; series: string; order: string; market: string; revision: string };
  source: string;
  page: number;
  fact: Fact;
}

export interface EvidenceEdit {
  add: Observation[];
  review: Observation[];
}

export interface RecordRow {
  observation: Observation;
  reviewer: string | null;
}

const contacts = { lead: "Ader", terminal: "Klemme", pin: "Pin", port: "Port" };
export const roles: Record<string, string> = {
  l: "L", n: "N", pe: "PE", shield: "Schirm", coil_a1: "Spule A1", coil_a2: "Spule A2",
  contact_common: "Gemeinsam", contact_make: "Schliesser", contact_break: "Öffner",
  signal_in: "Eingang", signal_out: "Ausgang", plus: "Plus", zero: "Null", reference: "Bezug", bus: "Bus", other: "Weitere",
};

export function describe(f: Fact) {
  switch (f.field) {
    case "supply": return f.millivolts / 1000 + " V " + f.current.toUpperCase().replace("_", "/");
    case "protocol": return "Schnittstelle " + f.name;
    case "endpoint": return [contacts[f.kind], f.name, f.function, roles[f.role] ?? f.role].join(" · ");
    case "signal": return f.function + " · " + f.code;
    case "scaling": return f.function + " · " + f.low + " bis " + f.high + " " + f.unit;
  }
}

export function checklist(records: RecordRow[], selected: Observation[], pending: Observation[]) {
  return [...records.map(r => r.observation), ...pending].map((item, i) => {
    const v = item.variant;
    return {
      item,
      text: [v.maker, v.order, v.series, v.market, v.revision, item.source, "S. " + item.page, describe(item.fact)].join(" · "),
      reviewer: records[i]?.reviewer,
      pending: i >= records.length,
      checked: selected.includes(item),
    };
  });
}

export function measurement(text: string): number {
  const n = text.trim().replace(",", ".");
  return /^-?\d+(?:\.\d+)?$/.test(n) ? Number(n) : NaN;
}

export function millivolts(text: string): number {
  const value = text.trim().replace(",", ".");
  if (!/^\d+(?:\.\d{1,3})?$/.test(value)) return NaN;
  const [volts, fraction = ""] = value.split(".");
  return Number(volts + fraction.padEnd(3, "0"));
}

export function complete(f: Fact) {
  switch (f.field) {
    case "supply": return Number.isSafeInteger(f.millivolts) && f.millivolts > 0 && f.millivolts <= 0xffffffff;
    case "protocol": return !!f.name.trim();
    case "endpoint": return !!f.name.trim() && !!f.function.trim();
    case "signal": return !!f.function.trim() && !!f.code.trim();
    case "scaling": return !!f.function.trim() && Number.isSafeInteger(f.low) && Number.isSafeInteger(f.high) && f.low !== f.high && !!f.unit.trim();
  }
}
