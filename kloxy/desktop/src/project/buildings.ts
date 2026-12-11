// The building structure and plants of the project as the window «Gebäude und Anlagen» shows them (as
// `kxcore::buildings`): the tree in order, which part may lie in which, what keeps a part or plant from being saved.
// Pure functions, tested in node (desktop/tests/buildings.test.ts).

export type SpaceKind = "site" | "building" | "floor" | "room" | "zone";
export type Progress = "planned" | "in-progress" | "commissioned";

export interface Address {
  street: string;
  postcode: string;
  place: string;
  region: string;
  country: string;
}

export interface SpaceRow {
  id: string;
  kind: SpaceKind;
  kind_label: string;
  parent: string | null;
  code: string;
  name: string;
  usage: string;
  address: Address;
  register_id: string;
  from_ifc: boolean;
  location: string;
}

export interface PlantRow {
  id: string;
  code: string;
  name: string;
  function: string;
  trade: string | null;
  progress: Progress;
  status: string;
  serves: string[];
}

export interface StructureOut {
  has_project: boolean;
  spaces: SpaceRow[];
  plants: PlantRow[];
  trades: [string, string][];
}

export interface SpaceIn {
  kind: SpaceKind;
  parent: string | null;
  code: string;
  name: string;
  usage: string;
  address: Address;
  register_id: string;
}

export interface PlantIn {
  code: string;
  name: string;
  function: string;
  trade: string | null;
  progress: Progress;
  serves: string[];
}

/** The kinds of parts with their German names (as `kxproject::SpaceKind`). */
export const SPACE_KINDS: [SpaceKind, string][] = [
  ["site", "Areal"],
  ["building", "Gebäude"],
  ["floor", "Geschoss"],
  ["room", "Raum"],
  ["zone", "Zone"],
];

export const PROGRESS: [Progress, string][] = [
  ["planned", "Geplant"],
  ["in-progress", "In Ausführung"],
  ["commissioned", "In Betrieb"],
];

/** May a part of `kind` lie in one of `parent` (null: at the top)? As `SpaceKind::may_lie_in`. */
export function mayLieIn(kind: SpaceKind, parent: SpaceKind | null): boolean {
  switch (kind) {
    case "site":
      return parent === null;
    case "building":
      return parent === null || parent === "site";
    case "floor":
      return parent === "building";
    case "room":
      return parent === "floor";
    case "zone":
      return parent === "site" || parent === "building" || parent === "floor";
  }
}

/** The kind a new part inside `parent` most likely has. */
export function childKind(parent: SpaceKind | null): SpaceKind {
  switch (parent) {
    case null:
      return "building";
    case "site":
      return "building";
    case "building":
      return "floor";
    case "floor":
      return "room";
    default:
      return "room";
  }
}

/** The parts in tree order (each after its parent, siblings by code), with their depth. */
export function tree(spaces: SpaceRow[]): { row: SpaceRow; depth: number }[] {
  const kids = new Map<string | null, SpaceRow[]>();
  const ids = new Set(spaces.map((s) => s.id));
  for (const s of spaces) {
    const p = s.parent && ids.has(s.parent) ? s.parent : null;
    kids.set(p, [...(kids.get(p) ?? []), s]);
  }
  const out: { row: SpaceRow; depth: number }[] = [];
  const order = (a: SpaceRow, b: SpaceRow) => SPACE_KINDS.findIndex((k) => k[0] === a.kind) - SPACE_KINDS.findIndex((k) => k[0] === b.kind) || a.code.localeCompare(b.code, "de", { numeric: true });
  const walk = (p: string | null, depth: number) => {
    for (const s of (kids.get(p) ?? []).slice().sort(order)) {
      out.push({ row: s, depth });
      walk(s.id, depth + 1);
    }
  };
  walk(null, 0);
  return out;
}

/** `code name`, or the one that is set. */
export const spaceLabel = (s: { code: string; name: string }) => [s.code, s.name].filter(Boolean).join(" ") || "(ohne Namen)";

/** The parts a part of `kind` may lie in, without itself and what lies in it. */
export function parentChoices(spaces: SpaceRow[], kind: SpaceKind, self: string | null): SpaceRow[] {
  const below = new Set<string>();
  if (self) {
    below.add(self);
    let grew = true;
    while (grew) {
      grew = false;
      for (const s of spaces)
        if (s.parent && below.has(s.parent) && !below.has(s.id)) {
          below.add(s.id);
          grew = true;
        }
    }
  }
  return spaces.filter((s) => !below.has(s.id) && mayLieIn(kind, s.kind));
}

/** What keeps a part from being saved (German, one line); empty when it can be. */
export function spaceProblem(s: SpaceIn, spaces: SpaceRow[], self: string | null): string {
  if (!s.code.trim() && !s.name.trim()) return "Code oder Name angeben.";
  const parent = s.parent ? spaces.find((x) => x.id === s.parent) : undefined;
  if (!mayLieIn(s.kind, parent?.kind ?? null)) {
    const kind = SPACE_KINDS.find((k) => k[0] === s.kind)?.[1];
    return parent ? `Ein ${kind} kann nicht in «${spaceLabel(parent)}» liegen.` : `Ein ${kind} braucht einen Teil, in dem er liegt.`;
  }
  const code = s.code.trim();
  if (code && spaces.some((x) => x.id !== self && x.parent === s.parent && x.code === code)) return `«${code}» gibt es dort schon.`;
  return "";
}

/** What keeps a plant from being saved; empty when it can be. */
export function plantProblem(p: PlantIn, plants: PlantRow[], self: string | null): string {
  const code = p.code.trim().replace(/^=+/, "");
  if (!code) return "Die Anlage braucht einen Code (z. B. H12).";
  if (plants.some((x) => x.id !== self && x.code === code)) return `Die Anlage =${code} gibt es schon.`;
  return "";
}

export const emptyAddress = (): Address => ({ street: "", postcode: "", place: "", region: "", country: "" });

export const spaceIn = (s: SpaceRow): SpaceIn => ({ kind: s.kind, parent: s.parent, code: s.code, name: s.name, usage: s.usage, address: { ...s.address }, register_id: s.register_id });

export const plantIn = (p: PlantRow): PlantIn => ({ code: p.code, name: p.name, function: p.function, trade: p.trade, progress: p.progress, serves: [...p.serves] });
