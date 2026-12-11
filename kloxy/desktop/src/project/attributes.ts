// The attributes the company defines (window «Merkmale», as `kxcore::attributes`) and their values in the project:
// the kinds of value, a key from the label, what keeps an attribute from being saved. Pure functions, tested in node
// (desktop/tests/attributes.test.ts).

/** What a value holds, as `kxproject::ValueType` is written. */
export type ValueType = "text" | "bool" | "date" | "money" | { number: { unit: string } } | { choice: string[] } | { ref: string };

export interface AttributeDef {
  key: string;
  label: string;
  /** `project` or the code of an object kind (`plant`) */
  applies_to: string;
  value_type: ValueType;
  required: boolean;
}

export interface AttributeRow {
  def: AttributeDef;
  type_label: string;
  of_label: string;
  used: number;
}

export interface AttributesOut {
  message: string;
  attributes: AttributeRow[];
  kinds: [string, string][];
}

export interface ValueRow {
  attribute: string;
  key: string;
  label: string;
  value_type: ValueType;
  type_label: string;
  required: boolean;
  text: string;
}

export type TypeKind = "text" | "number" | "bool" | "date" | "money" | "choice" | "ref";

export const TYPE_KINDS: [TypeKind, string][] = [
  ["text", "Text"],
  ["number", "Zahl"],
  ["bool", "Ja/Nein"],
  ["date", "Datum"],
  ["money", "Betrag"],
  ["choice", "Auswahl"],
  ["ref", "Verweis"],
];

export const typeKind = (t: ValueType): TypeKind => (typeof t === "string" ? t : "number" in t ? "number" : "choice" in t ? "choice" : "ref");

/** The type of `kind`, keeping unit, choices and referenced kind of `from` where they fit. */
export function withKind(kind: TypeKind, from: ValueType): ValueType {
  switch (kind) {
    case "number":
      return { number: { unit: typeof from === "object" && "number" in from ? from.number.unit : "" } };
    case "choice":
      return { choice: typeof from === "object" && "choice" in from ? from.choice : [] };
    case "ref":
      return { ref: typeof from === "object" && "ref" in from ? from.ref : "plant" };
    default:
      return kind;
  }
}

/** The choices as the window edits them: one per line. */
export const choicesText = (t: ValueType) => (typeof t === "object" && "choice" in t ? t.choice.join("\n") : "");
export const parseChoices = (text: string) => text.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);

/** A key from a German label: `Garantie bis` → `garantie_bis`. */
export function keyFrom(label: string): string {
  const k = label
    .toLowerCase()
    .replace(/ä/g, "ae")
    .replace(/ö/g, "oe")
    .replace(/ü/g, "ue")
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
  return /^[a-z]/.test(k) ? k : k ? `m_${k}` : "";
}

export const emptyDef = (applies_to = "plant"): AttributeDef => ({ key: "", label: "", applies_to, value_type: "text", required: false });

/** What keeps `d` from being saved (German, one line); empty when it can be. `old`: the attribute it replaces. */
export function defProblem(d: AttributeDef, rows: AttributeRow[], old: { of: string; key: string } | null): string {
  if (!d.label.trim()) return "Das Merkmal braucht eine Bezeichnung.";
  if (!/^[a-z][a-z0-9_]*$/.test(d.key)) return "Schlüssel: Kleinbuchstaben, Ziffern und _, zuerst ein Buchstabe (z. B. garantie_bis).";
  if (typeKind(d.value_type) === "choice" && !parseChoices(choicesText(d.value_type)).length) return "Eine Auswahl braucht mindestens einen Wert.";
  const taken = rows.some((r) => r.def.applies_to === d.applies_to && r.def.key === d.key && !(old && old.of === r.def.applies_to && old.key === r.def.key));
  return taken ? `Für diese Art gibt es schon ein Merkmal «${d.key}».` : "";
}

/** The attributes grouped by what they are set on, in the order the core gives them. */
export function grouped(rows: AttributeRow[]): [string, AttributeRow[]][] {
  const out: [string, AttributeRow[]][] = [];
  for (const r of rows) {
    const g = out.find(([l]) => l === r.of_label);
    if (g) g[1].push(r);
    else out.push([r.of_label, [r]]);
  }
  return out;
}

/** The options a value of type `t` is picked from; null when it is typed. */
export function valueOptions(t: ValueType): string[] | null {
  if (t === "bool") return ["ja", "nein"];
  if (typeof t === "object" && "choice" in t) return t.choice;
  return null;
}

/** A hint for typing a value of type `t`. */
export function valuePlaceholder(t: ValueType): string {
  if (t === "date") return "TT.MM.JJJJ";
  if (t === "money") return "1'250.00";
  if (typeof t === "object" && "number" in t) return t.number.unit ? `Zahl in ${t.number.unit}` : "Zahl";
  if (typeof t === "object" && "ref" in t) return "Name im Projekt";
  return "";
}
