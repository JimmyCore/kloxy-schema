// The objects of the project as rows of the project tree, with their links in both directions (as
// `kxcore::projecttree`). Pure functions, tested in node (desktop/tests/objectTree.test.ts).

export interface LinkRow {
  id: string;
  kind: string;
  kind_label: string;
  label: string;
}

export interface TreeGroup {
  kind: string;
  label: string;
  items: LinkRow[];
}

export interface ProjectTreeOut {
  has_project: boolean;
  groups: TreeGroup[];
}

export interface ObjectLinks {
  to: LinkRow[];
  from: LinkRow[];
}

/** The part of a label after the kind word: `Anlage «=L01 Lüftung»` → `=L01 Lüftung`. */
export function plainLabel(l: LinkRow): string {
  const m = /^[^«]*«(.*)»$/.exec(l.label.trim());
  return m ? m[1] : l.label;
}

/** The links of an object as rows: what it refers to (→) and what refers to it (←), each kind apart. */
export function linkRows(links: ObjectLinks): { arrow: "→" | "←"; link: LinkRow }[] {
  const order = (a: LinkRow, b: LinkRow) => a.kind_label.localeCompare(b.kind_label, "de") || a.label.localeCompare(b.label, "de", { numeric: true });
  return [...links.to.slice().sort(order).map((link) => ({ arrow: "→" as const, link })), ...links.from.slice().sort(order).map((link) => ({ arrow: "←" as const, link }))];
}

/** Objects whose label contains the text, per kind; empty groups go. */
export function filterTree(t: ProjectTreeOut, needle: string): TreeGroup[] {
  const n = needle.trim().toLowerCase();
  return t.groups.map((g) => ({ ...g, items: n ? g.items.filter((i) => i.label.toLowerCase().includes(n)) : g.items })).filter((g) => g.items.length > 0);
}
