// Rows of the symbol explorer (src/symbols/explorerRows.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { LIBS, buildRows, families, fitsWorkspace, representation, scopeOfKey, symbolCaption, searchRows, sections, symRows, words, type Row, type SymEntry } from "../src/symbols/explorerRows.ts";
import type { FachInfo, SymFound, SymTree, TreeSym } from "../src/symbols/ipc.ts";

const sym = (id: string, o: Partial<TreeSym> = {}): TreeSym => ({
  id,
  name: id,
  kind: "MGer",
  meaning: { device_class: "equipment", title: "Weitere Geräte", role: "main", view: "electrical" },
  duplicate_id: false,
  letter: "",
  art: "",
  device: true,
  pins: 2,
  principle: false,
  fach: "antriebe",
  family: "",
  family_title: "",
  variant: "",
  shadowed: "",
  ...o,
});

const fach: FachInfo[] = [
  { key: "antriebe", title: "Motoren und Antriebe", principle: false, hint: "Motoren", aside: false },
  { key: "schutz", title: "Schutz", principle: false, hint: "", aside: false },
  { key: "leer", title: "Leer", principle: false, hint: "", aside: false },
];

/** Company library `firma.ewl` (own) and a third-party one `grund.ewl`. */
const tree: SymTree = {
  total: 6,
  fach,
  libs: [
    {
      name: "Firma Elektro",
      label: "Firma Elektro",
      path: "C:/lib/firma.ewl",
      company: true,
      count: 3,
      sectors: [
        {
          code: "E",
          name: "Elektro",
          count: 3,
          groups: [
            { code: "A", name: "Antriebe", syms: [sym("FE1", { name: "Motor" }), sym("FE2", { fach: "schutz", name: "Sicherung" })] },
            { code: "B", name: "Schuetze", syms: [sym("FE10", { family: "Schuetz", family_title: "Schuetz", variant: "-10", fach: "schutz" })] },
          ],
        },
      ],
    },
    {
      name: "Grundsymbole",
      label: "Grundsymbole",
      path: "C:/lib/grund.ewl",
      company: false,
      count: 3,
      sectors: [
        {
          code: "G",
          name: "Grund",
          count: 3,
          groups: [{ code: "G", name: "G", syms: [sym("GS1", { name: "Pumpe" }), sym("GS2", { name: "Prinzip", principle: true }), sym("GS3", { fach: "schutz", shadowed: "FE2" })] }],
        },
      ],
    },
  ],
};

const lists = { favs: [] as string[], recent: [] as string[], rev: 0 };

test("words splits on whitespace, lower-cases and drops empties", () => {
  assert.deepEqual(words("  Motor   PUMPE "), ["motor", "pumpe"]);
  assert.deepEqual(words(""), []);
  assert.deepEqual(words("   "), []);
});

test("scopeOfKey reads library, sector and group out of a store key", () => {
  assert.deepEqual(scopeOfKey("L:C:/lib/firma.ewl"), { library: "C:/lib/firma.ewl", sector: null, group: null });
  assert.deepEqual(scopeOfKey("L:C:/lib/firma.ewl/E"), { library: "C:/lib/firma.ewl", sector: "E", group: null });
  assert.deepEqual(scopeOfKey("L:C:/lib/Firma.EWL/E/A"), { library: "C:/lib/Firma.EWL", sector: "E", group: "A" });
  assert.deepEqual(scopeOfKey("L:C:/lib/folder"), { library: "C:/lib/folder", sector: null, group: null }, "no .ewl in the path: the whole rest is the library");
  assert.equal(scopeOfKey("F:antriebe"), null, "a subject group is no library");
  assert.equal(scopeOfKey(LIBS), null);
});

test("fitsWorkspace: principle shows principle symbols, everything else the rest", () => {
  const e = (principle: boolean) => ({ sym: sym("X", { principle }) }) as SymEntry;
  assert.equal(fitsWorkspace(e(true), "prinzip"), true);
  assert.equal(fitsWorkspace(e(false), "prinzip"), false);
  assert.equal(fitsWorkspace(e(false), "elektro"), true);
  assert.equal(fitsWorkspace(e(true), "sps"), false);
});

test("sections: subject groups hold own symbols, foreign ones sit in a sub node, the store lists every library", () => {
  const { roots, byId } = sections(tree);
  assert.deepEqual(byId.get("FE1")?.where, "Firma Elektro › Elektro › Antriebe");
  assert.equal(byId.get("GS1")?.own, false);
  assert.equal(byId.get("FE1")?.editable, true, "Firma Elektro may be edited");
  assert.equal(byId.get("GS1")?.editable, false);
  assert.deepEqual(
    roots.map((r) => r.key),
    ["F:antriebe", "F:schutz", LIBS],
    "empty subject groups are dropped, the store comes last",
  );
  const antriebe = roots[0];
  assert.deepEqual(antriebe.syms.map((e) => e.sym.id), ["FE1"]);
  assert.deepEqual(antriebe.children.map((c) => [c.key, c.label, c.syms.map((e) => e.sym.id)]), [["F:antriebe|C:/lib/grund.ewl", "Grundsymbole", ["GS1", "GS2"]]]);
  const schutz = roots[1];
  // GS3 has an own version (shadowed): it appears only in the store
  assert.deepEqual(schutz.syms.map((e) => e.sym.id), ["FE2", "FE10"]);
  assert.equal(schutz.children.length, 0);
  const store = roots[2];
  assert.deepEqual(store.children.map((c) => c.key), ["L:C:/lib/firma.ewl", "L:C:/lib/grund.ewl"]);
  // the store shows a group node per group, but a sector with one group lists its symbols directly
  const grund = store.children[1];
  assert.deepEqual(grund.children.map((c) => [c.key, c.syms.length, c.children.length]), [["L:C:/lib/grund.ewl/G", 3, 0]]);
  const firma = store.children[0];
  assert.deepEqual(firma.children[0].children.map((c) => c.key), ["L:C:/lib/firma.ewl/E/A", "L:C:/lib/firma.ewl/E/B"]);
});

test("sections: without any company library every library counts as own", () => {
  const t: SymTree = { ...tree, libs: tree.libs.map((l) => ({ ...l, company: false })) };
  const { byId } = sections(t);
  assert.ok([...byId.values()].every((e) => e.own));
});

test("families merge variants at the place of the first one, sorted by id", () => {
  const e = (id: string, family: string, lib = "L"): SymEntry => ({ sym: sym(id, { family }), lib, source: "L", company: true, editable: false, where: "", own: true });
  const out = families([e("K11", "K"), e("X1", ""), e("K10", "K"), e("K10", "K", "M")]);
  assert.deepEqual(out.map((x) => x.sym.id), ["K10", "X1", "K10"], "the head takes the first variant by id; the other library has its own family");
  assert.deepEqual(out[0].fam?.map((x) => x.sym.id), ["K10", "K11"]);
  assert.equal(out[2].fam, undefined, "a family of one is just a symbol");
  assert.equal(out[1].fam, undefined);
});

test("symRows: a family is one row with a count, its variants appear when open", () => {
  const fam = families(["K10", "K11"].map((id) => ({ sym: sym(id, { family: "K" }), lib: "L", source: "L", company: true, editable: false, where: "", own: true }) as SymEntry))[0];
  const closed: Row[] = [];
  symRows(closed, "k", "p", 1, fam, () => false);
  assert.equal(closed.length, 1);
  assert.deepEqual(closed[0].t === "sym" && closed[0].fam, { key: "V:L|K10", open: false, n: 2 });
  const open: Row[] = [];
  symRows(open, "k", "p", 1, fam, (k) => k === "V:L|K10");
  assert.deepEqual(open.map((r) => [r.key, r.depth, r.parent, r.t === "sym" && !!r.variant]), [["k", 1, "p", false], ["k|K10", 2, "k", true], ["k|K11", 2, "k", true]]);
  const single: Row[] = [];
  symRows(single, "s", "p", 1, { sym: sym("A"), lib: "L", source: "L", company: true, editable: false, where: "", own: true }, () => true);
  assert.equal(single.length, 1);
  assert.equal(single[0].t === "sym" && single[0].fam, undefined);
});

test("buildRows: closed nodes show only themselves, open ones their symbols and children", () => {
  const { roots, byId } = sections(tree);
  const closed = buildRows(roots, byId, lists, new Set());
  assert.deepEqual(closed.map((r) => [r.key, r.t === "node" && r.count, r.t === "node" && r.open]), [["F:antriebe", 3, false], ["F:schutz", 2, false], [LIBS, 6, false]]);
  const open = buildRows(roots, byId, lists, new Set(["F:antriebe"]));
  assert.deepEqual(open.map((r) => r.key), ["F:antriebe", "F:antriebe|FE1", "F:antriebe|C:/lib/grund.ewl", "F:schutz", LIBS]);
  const sub = open[2];
  assert.equal(sub.t === "node" && sub.parent, "F:antriebe");
  assert.equal(open[1].depth, 1);
});

test("buildRows: favorites and recent come first and skip unknown ids", () => {
  const { roots, byId } = sections(tree);
  const rows = buildRows(roots, byId, { favs: ["fe1", "NOPE"], recent: [], rev: 0 }, new Set(["fav", "recent"]));
  assert.deepEqual(rows.map((r) => r.key).slice(0, 2), ["fav", "fav|FE1"], "ids match case-insensitively; empty lists have no node");
  assert.ok(!rows.some((r) => r.key === "recent"));
});

test("buildRows with a filter hides symbols and empty sections", () => {
  const { roots, byId } = sections(tree);
  const onlyGs1 = (e: SymEntry) => e.sym.id === "GS1";
  const rows = buildRows(roots, byId, lists, new Set(["F:antriebe", "F:antriebe|C:/lib/grund.ewl"]), onlyGs1);
  assert.deepEqual(rows.map((r) => r.key), ["F:antriebe", "F:antriebe|C:/lib/grund.ewl", "F:antriebe|C:/lib/grund.ewl|GS1", LIBS]);
  assert.equal(rows[0].t === "node" && rows[0].count, 1);
  assert.ok(!rows.some((r) => r.key === "F:schutz"), "a section without a fitting symbol disappears");
});

const hit = (id: string, o: Partial<SymFound> = {}): SymFound => ({ id, name: id, meaning: sym(id).meaning, principle: false, device: true, fach: "antriebe", own: true, library: "Firma Elektro", via: "", aside: false, family: "", variants: [], ...o });

test("searchRows: own hits by subject group, foreign ones closed while own exist", () => {
  const { byId } = sections(tree);
  const fachMap = new Map(fach.map((f) => [f.key, f]));
  const found = [hit("FE1"), hit("FE2", { fach: "schutz" }), hit("GS1", { own: false, library: "Grundsymbole" })];
  const rows = searchRows(found, byId, fachMap, new Set(), null, []);
  assert.deepEqual(rows.map((r) => [r.key, r.t]), [["Q:antriebe", "node"], ["Q:antriebe|FE1", "sym"], ["Q:schutz", "node"], ["Q:schutz|FE2", "sym"], ["Q:lib:Grundsymbole", "node"]]);
  const lib = rows[4];
  assert.equal(lib.t === "node" && lib.open, false);
  assert.equal(lib.t === "node" && lib.label, "Weitere aus Grundsymbole");
  // the user opens the foreign node
  const opened = searchRows(found, byId, fachMap, new Set(["Q:lib:Grundsymbole"]), null, []);
  assert.equal(opened.at(-1)?.key, "Q:lib:Grundsymbole|GS1");
  // the user closes a subject group
  const shut = searchRows(found, byId, fachMap, new Set(["Q:antriebe"]), null, []);
  assert.deepEqual(shut.map((r) => r.key).slice(0, 2), ["Q:antriebe", "Q:schutz"]);
});

test("searchRows: without own hits the foreign ones are open; the sheet kind filters", () => {
  const { byId } = sections(tree);
  const fachMap = new Map(fach.map((f) => [f.key, f]));
  const found = [hit("GS1", { own: false, library: "Grundsymbole" }), hit("GS2", { own: false, library: "Grundsymbole", principle: true })];
  const rows = searchRows(found, byId, fachMap, new Set(), false, []);
  assert.deepEqual(rows.map((r) => r.key), ["Q:lib:Grundsymbole", "Q:lib:Grundsymbole|GS1"]);
  const all = searchRows(found, byId, fachMap, new Set(), null, []);
  assert.equal(all.length, 3);
  const ids = searchRows([hit("UNKNOWN")], byId, fachMap, new Set(), null, []);
  assert.deepEqual(ids, [], "hits missing in the tree are dropped");
});

test("searchRows: the aside node is named after what it holds, articles get their own node", () => {
  const { byId } = sections(tree);
  const fachMap = new Map([...fach, { key: "schrank", title: "Schrank", principle: false, hint: "", aside: true }].map((f) => [f.key, f]));
  const art = { typ: "T1", name: "n", maker: "m", group: "", article_no: "", source: "katalog", price: null, symbol: "FE1", missing: "" };
  const rows = searchRows([hit("FE1", { aside: true, fach: "schrank" }), hit("GS2", { aside: true, own: false, principle: true })], byId, fachMap, new Set(), null, [art]);
  assert.deepEqual(rows.map((r) => r.key), ["Q:art", "Q:art|katalog|T1", "Q:aside"], "the aside node is closed because other rows exist");
  const aside = rows.find((r) => r.key === "Q:aside");
  assert.equal(aside?.t === "node" && aside.label, "Andere Blattart und Schrankansichten", "one aside hit is a cabinet view, the other another sheet kind");
  const artNode = rows.find((r) => r.key === "Q:art");
  assert.equal(artNode?.t === "node" && artNode.count, 1);
  assert.equal(rows.find((r) => r.t === "article")?.parent, "Q:art");
});

test("searchRows: a hit with variants stands for its family and opens to the variants", () => {
  const { byId } = sections(tree);
  const fachMap = new Map(fach.map((f) => [f.key, f]));
  const found = [hit("FE10", { fach: "schutz", variants: [{ id: "FE10", label: "-10" }, { id: "FE2", label: "-2" }] })];
  const rows = searchRows(found, byId, fachMap, new Set(), null, []);
  const head = rows[1];
  assert.equal(head.t === "sym" && head.fam?.n, 2);
  assert.equal(rows.length, 2, "variants stay hidden by default");
  const open = searchRows(found, byId, fachMap, new Set(["V:C:/lib/firma.ewl|FE10"]), null, []);
  assert.deepEqual(open.map((r) => r.key), ["Q:schutz", "Q:schutz|FE10", "Q:schutz|FE10|FE10", "Q:schutz|FE10|FE2"]);
});

test("one class spans sources and views, with local variants and an independent protection device", () => {
  const example = structuredClone(tree);
  const motor: TreeSym["meaning"] = { device_class: "motor", title: "Motoren", role: "main", view: "electrical" };
  const local = example.libs[0].sectors[0].groups;
  local[0].syms = [
    sym("M1", { name: "Motor 1~", meaning: motor, family: "M1", variant: "1~", pins: 2 }),
    sym("M2", { name: "Motor 3~", meaning: motor, family: "M1", variant: "3~", pins: 3 }),
  ];
  local[1].syms = [sym("Q", { name: "Motor", meaning: { ...motor, device_class: "protection", title: "Schutzgeräte" } })];
  example.libs[1].sectors[0].groups[0].syms = [
    sym("X1", { name: "Zuluft", meaning: motor, fach: "leer", family: "M1" }),
    sym("X2", { name: "Pumpe", meaning: { ...motor, view: "principle", role: "linked" }, principle: true }),
    sym("X3", { name: "Motor", meaning: motor, shadowed: "M2" }),
  ];
  const { roots, byId } = sections(example, "classes");
  assert.deepEqual(roots.map((s) => s.label), ["Motoren", "Schutzgeräte"]);
  assert.deepEqual(roots[0].syms.map((e) => [e.source, e.sym.id]), [["Firma Elektro", "M1"], ["Grundsymbole", "X1"], ["Grundsymbole", "X2"]]);
  assert.deepEqual(roots[0].syms[0].fam?.map((v) => v.sym.pins), [2, 3]);
  assert.equal(representation(byId.get("X2")!.sym), "Prinzip · Verknüpfte Ansicht");
  const principle = buildRows(roots, byId, lists, new Set(["D:motor"]), (e) => fitsWorkspace(e, "prinzip"));
  assert.deepEqual(principle.map((r) => r.key), ["D:motor", "D:motor|X2"]);
  const hits = [hit("M2"), hit("X1", { own: false }), hit("Q")];
  const search = searchRows(hits, byId, new Map(), new Set(), null, [], "classes");
  assert.deepEqual(search.map((r) => r.key), ["Q:D:motor", "Q:D:motor|M2", "Q:D:motor|X1", "Q:D:protection", "Q:D:protection|Q"]);
  assert.equal(symbolCaption("D:motor|X2", byId.get("X2")!), "Grundsymbole · Prinzip");
  assert.equal(symbolCaption("L:grund.ewl/G|X2", byId.get("X2")!), "X2 · Prinzip");
  const source = sections(example, "sources");
  assert.equal(source.roots[1].children[0].syms[2].sym.id, "X3");
  assert.equal(source.roots[1].depth, 0);
});

test("generic classes stay browsable by trade without assigning a class from a display name", () => {
  const { roots } = sections(tree, "classes");
  assert.deepEqual(roots.map((r) => r.key), ["D:equipment"]);
  assert.deepEqual(roots[0].children.map((c) => c.label), ["Motoren und Antriebe", "Schutz"]);
  assert.equal(roots[0].children[0].syms[0].sym.name, "Motor");
});

test("the source view keeps collisions visible without making the wrong symbol selectable", () => {
  const example = structuredClone(tree);
  example.libs[0].company = false;
  example.libs[0].label = example.libs[1].label;
  example.libs[0].sectors[0].groups[0].syms = [sym("gs1", { duplicate_id: true, name: "Kollision" })];
  const { roots, byId } = sections(example, "sources");
  assert.equal(byId.get("GS1")?.lib, example.libs[1].path, "the id resolver wins even when the display order changes");
  assert.equal(byId.get("GS1")?.company, false, "no company folder does not turn a third-party symbol into a company symbol");
  assert.notEqual(roots[0].label, roots[1].label);
  const [first] = roots;
  const rows = buildRows(roots, byId, lists, new Set([first.key, first.children[0].key, first.children[0].children[0].key]));
  assert.ok(rows.some((r) => r.t === "info" && r.text.includes("Kennung belegt")));
  assert.ok(!rows.some((r) => r.t === "sym" && r.e.sym.name === "Kollision"));
  const search = searchRows([hit("FE10"), hit("GS1")], byId, new Map(), new Set(), null, [], "sources");
  assert.deepEqual(search.filter((r) => r.t === "node").map((r) => r.label), roots.map((s) => s.label));
});
