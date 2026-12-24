// Personal libraries are navigation, not copies of the source drawings.
import type { Section, SymEntry } from "./explorerRows";
import type { SymFound } from "./ipc";

export interface Member {
  lib: string;
  id: string;
}

export interface Folder {
  key: string;
  name: string;
  symbols: Member[];
  children: Folder[];
}

export interface LibraryLayout {
  roots: Folder[];
  active: string;
}

export const LAYOUT_KEY = "sg.symbols.libraries.v1";

export function folder(name: string): Folder {
  return { key: "U:" + crypto.randomUUID(), name, symbols: [], children: [] };
}

export function member(e: SymEntry): Member {
  return { lib: e.lib, id: e.sym.id };
}

export function resolveMember(ref: Member, byId: Map<string, SymEntry>): SymEntry | undefined {
  const e = byId.get(ref.id.toUpperCase());
  return e?.lib === ref.lib ? e : undefined;
}

/** A snapshot of the visible classification, including each concrete variant. */
export function copyStandard(sections: Section[]): Folder[] {
  return sections.map((s) => ({
    ...folder(s.label),
    symbols: s.syms.flatMap((e) => (e.fam ?? [e]).map(member)),
    children: copyStandard(s.children),
  }));
}

export function outline(root: Folder): { item: Folder; depth: number; parent?: Folder }[] {
  const entries: { item: Folder; depth: number; parent?: Folder }[] = [];
  function walk(item: Folder, depth: number, parent?: Folder) {
    entries.push({ item, depth, parent });
    for (const c of item.children) walk(c, depth + 1, item);
  }
  walk(root, 0);
  return entries;
}

/** Change only the ancestors of a modified folder. The saved version stays available for Cancel. */
export function updateFolder(root: Folder, next: Folder): Folder {
  if (root.key === next.key) return next;
  const children = root.children.map((child) => updateFolder(child, next));
  return children.some((c, i) => c !== root.children[i]) ? { ...root, children } : root;
}

export const MAX_FOLDER_DEPTH = 23;

export function copyFolder(item: Folder, siblings: Folder[]): Folder {
  const names = new Set(siblings.map((s) => s.name.trim().toLocaleLowerCase("de-CH")));
  const clone = (source: Folder): Folder => ({
    ...folder(source.name),
    symbols: source.symbols.map((ref) => ({ ...ref })),
    children: source.children.map(clone),
  });
  for (let n = 1; ; n++) {
    const suffix = n === 1 ? " (Kopie)" : " (Kopie " + n + ")";
    const name = item.name.trim().slice(0, 100 - suffix.length).trimEnd() + suffix;
    if (!names.has(name.toLocaleLowerCase("de-CH"))) return { ...clone(item), name };
  }
}

export function moveFolder(root: Folder, key: string, target: string | null): Folder {
  const row = outline(root).find(({ item }) => item.key === key);
  if (!row?.parent) return root;
  const rest = updateFolder(root, { ...row.parent, children: row.parent.children.filter((item) => item.key !== key) });
  if (target === null) return rest;
  const dest = outline(rest).find(({ item }) => item.key === target);
  if (!dest || outline(row.item).some((child) => dest.depth + 1 + child.depth > MAX_FOLDER_DEPTH)) return root;
  return updateFolder(rest, { ...dest.item, children: [...dest.item.children, row.item] });
}

export function setMember(item: Folder, ref: Member, add: boolean): Folder {
  const same = (s: Member) => s.lib === ref.lib && s.id.toUpperCase() === ref.id.toUpperCase();
  if (item.symbols.some(same) === add) return item;
  return { ...item, symbols: add ? [...item.symbols, ref] : item.symbols.filter((s) => !same(s)) };
}

/** Validate persisted data before walking it in the editor. Folder keys also control expansion. */
export function validateLayout(layout: LibraryLayout): string {
  const seen = new Set<string>();
  function check(items: Folder[], depth: number): string {
    if (!Array.isArray(items) || depth > MAX_FOLDER_DEPTH + 1) return "Zu viele Ordnerebenen oder ungültige Ordnerstruktur.";
    const names = new Set<string>();
    for (const item of items) {
      if (typeof item?.key !== "string" || !/^U:[\da-f-]+$/i.test(item.key) || seen.has(item.key) || !Array.isArray(item.symbols)) return "Ungültige Ordnerkennung.";
      seen.add(item.key);
      if (typeof item.name !== "string" || !item.name.trim()) return "Bitte alle Bibliotheken und Ordner benennen.";
      const name = item.name.trim().toLocaleLowerCase("de-CH");
      if (names.has(name) || (!depth && name === "kloxy-standard")) return "Dieser Name ist auf der gleichen Ebene bereits vergeben.";
      names.add(name);
      for (const s of item.symbols) {
        if (typeof s?.lib !== "string" || typeof s.id !== "string" || !s.id) return "Ungültiger Symbolverweis.";
      }
      const error = check(item.children, depth + 1);
      if (error) return error;
    }
    return "";
  }
  const error = check(layout.roots, 0);
  if (error) return error;
  return layout.active === "" || layout.roots.some((l) => l.key === layout.active) ? "" : "Unbekannte Bibliothek.";
}

export function readLayout(raw: string | null): LibraryLayout {
  if (raw === null) return { roots: [], active: "" };
  const data = JSON.parse(raw) as LibraryLayout;
  const error = validateLayout(data);
  if (error) throw new Error(error);
  return data;
}

/** Keep unresolved references in the saved folders. Never substitute another source that happens to use the same id. */
export function personalTree(root: Folder, byId: Map<string, SymEntry>, fit: ((e: SymEntry) => boolean) | null, q: string, hits: SymFound[]) {
  const terms = q.toLowerCase().split(/\s+/).filter(Boolean);
  const matches = (text: string) => terms.every((term) => text.toLowerCase().includes(term));
  const ids = new Set(hits.flatMap((h) => [h.id, ...h.variants.map((v) => v.id)]));
  const keys: string[] = [];
  let count = 0;
  let missing = 0;
  function project(item: Folder, depth: number, path: string): Section[] {
    const here = path ? `${path} › ${item.name}` : item.name;
    const syms: SymEntry[] = [];
    for (const ref of item.symbols) {
      const e = resolveMember(ref, byId);
      if (!e) {
        missing++;
        continue;
      }
      if (fit && !fit(e)) continue;
      if (terms.length && !ids.has(e.sym.id) && !matches(`${here} ${e.source} ${e.sym.id} ${e.sym.name} ${e.sym.meaning.title}`)) continue;
      syms.push(e);
    }
    const children = item.children.flatMap((c) => project(c, depth + 1, here));
    if (terms.length && !syms.length && !children.length) return [];
    count += syms.length;
    keys.push(item.key);
    return [{ key: item.key, label: item.name, hint: here, depth, lib: depth === 0, children, syms }];
  }
  const roots = project(root, 0, "");
  return { roots, keys, count, missing };
}

// Only label alternatives already checked by the core. Folder membership cannot grant compatibility.
export function graphicFolders(layout: LibraryLayout): (arg: string) => string[] {
  const paths = new Map<string, string[]>();
  const key = (r: Member) => JSON.stringify([r.lib, r.id.toUpperCase()]);
  function visit(item: Folder, prefix: string) {
    const path = prefix ? prefix + " › " + item.name : item.name;
    for (const ref of item.symbols) {
      const id = key(ref);
      const names = paths.get(id) ?? [];
      names.push(path);
      paths.set(id, names);
    }
    for (const child of item.children) visit(child, path);
  }
  for (const root of layout.roots) visit(root, "");
  return (arg) => paths.get(key(JSON.parse(arg))) ?? [];
}
