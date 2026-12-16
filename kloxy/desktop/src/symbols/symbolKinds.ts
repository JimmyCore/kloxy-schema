// Kinds and text fields of a symbol as the model names them: role, family, `Field`. Pure helpers without IPC.

/** Role of a symbol in its device (`kxmodel::Role`). */
export type SymRole = "main" | "part" | "linked" | "linked_part" | "other";

/** Kind of a symbol: role and family (`Ger_B`, `Kon_NC`, `Kle_X`); graphic = `other` without family. */
export interface SymKindOf {
  role: SymRole;
  family: string;
}

/** Text field of a symbol (`kxmodel::Field`). */
export type SymField = "tag" | "type" | "desc" | "place" | "location" | "pin" | "note" | "source" | "point" | "label" | { text: number } | { other: string };

/** A symbol without a device: plain drawing. */
export const GRAPHIC: SymKindOf = { role: "other", family: "" };

export const sameKind = (a: SymKindOf | null | undefined, b: SymKindOf | null | undefined): boolean => (!a || !b ? a === b : a.role === b.role && a.family === b.family);

/** Stable string for a field, for `<select>` values and keys (`tag`, `text1`, `other:sXyz`). */
export const fieldKey = (f: SymField): string => (typeof f === "string" ? f : "text" in f ? `text${f.text}` : `other:${f.other}`);

/** The field a key from `fieldKey` stands for. */
export function fieldOf(key: string): SymField {
  if (/^text\d+$/.test(key)) return { text: Number(key.slice(4)) };
  if (key.startsWith("other:")) return { other: key.slice(6) };
  return key as SymField;
}

export const sameField = (a: SymField, b: SymField): boolean => fieldKey(a) === fieldKey(b);

const SHORT: Record<string, string> = { tag: "BMK", text1: "Text 1", desc: "Bezeichnung", type: "Typ", text2: "Text 2", text3: "Text 3", text4: "Text 4", note: "Bemerkung", place: "Ort", location: "Lage" };

/** Short name of a field on the drawing surface. */
export const fieldShort = (f: SymField): string => SHORT[fieldKey(f)] ?? (typeof f === "object" && "other" in f ? f.other : fieldKey(f));

const ROLE: Record<SymRole, string> = { main: "Haupt", part: "Teil", linked: "Verweis", linked_part: "Verweisteil", other: "" };

/** Kind as text where no kinds table row names it: family and role (`Ger_B Haupt`), `Grafik` for plain drawings. */
export function kindText(k: SymKindOf): string {
  if (!k.family && k.role === "other") return "Grafik";
  return [k.family, ROLE[k.role]].filter(Boolean).join(" ");
}
