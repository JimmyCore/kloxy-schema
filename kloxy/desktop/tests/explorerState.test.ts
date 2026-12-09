// Decisions of the symbol explorer (src/symbols/explorerState.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  articleTip,
  clampIndex,
  collapseOpen,
  collapseSearch,
  countHits,
  firstPick,
  flip,
  infoText,
  keyAction,
  markSegments,
  nodeDefault,
  openTo,
  pageRows,
  previewTop,
  scrollFor,
  toggleTo,
  visibleRange,
  type KeyCtx,
} from "../src/symbols/explorerState.ts";
import type { Row, SymEntry } from "../src/symbols/explorerRows.ts";
import type { ArtHit, SymFound } from "../src/symbols/ipc.ts";

const entry = { sym: { id: "A" } } as SymEntry;
const node = (key: string, o: Partial<Extract<Row, { t: "node" }>> = {}): Row => ({ t: "node", key, parent: "", depth: 0, label: key, count: 1, open: false, lib: true, ...o });
const symRow = (key: string, parent = "", fam?: { key: string; open: boolean; n: number }): Row => ({ t: "sym", key, parent, depth: 1, e: entry, fam });
const article = (key: string): Row => ({ t: "article", key, parent: "", depth: 1, a: {} as ArtHit });

test("markSegments splits a name into matching and plain runs", () => {
  assert.deepEqual(markSegments("Motor Schutz", ["mot"]), [{ text: "Mot", hit: true }, { text: "or Schutz", hit: false }]);
  assert.deepEqual(markSegments("Motor", ["o"]), [{ text: "M", hit: false }, { text: "o", hit: true }, { text: "t", hit: false }, { text: "o", hit: true }, { text: "r", hit: false }]);
  assert.deepEqual(markSegments("abcd", ["ab", "bc"]), [{ text: "abc", hit: true }, { text: "d", hit: false }], "overlapping words merge into one run");
  assert.deepEqual(markSegments("Pumpe", ["PUMPE"].map((w) => w.toLowerCase())), [{ text: "Pumpe", hit: true }], "match ignores case, text keeps it");
  assert.deepEqual(markSegments("Pumpe", []), [{ text: "Pumpe", hit: false }]);
  assert.deepEqual(markSegments("Pumpe", ["x"]), [{ text: "Pumpe", hit: false }]);
  assert.deepEqual(markSegments("", ["x"]), []);
  assert.equal(markSegments("aXbX", ["x"]).map((s) => s.text).join(""), "aXbX", "the runs always add up to the text");
});

const art = (o: Partial<ArtHit> = {}): ArtHit => ({ typ: "LC1D09", name: "Schuetz 9 A", maker: "Schneider", group: "Schuetze", article_no: "123", source: "katalog", price: null, symbol: "FE10", missing: "", ...o });

test("articleTip lists what is known and ends with what setting does", () => {
  assert.equal(articleTip(art()), "Schneider LC1D09\nSchuetz 9 A\nArtikelnummer 123\nArtikelgruppe Schuetze\nArtikelstamm\nSetzen: Symbol FE10 mit Typ und Anschlussnamen");
  assert.equal(articleTip(art({ maker: "", article_no: "", group: "", source: "artikeldaten", symbol: "", missing: "Kein Symbol fuer LC1D09" })), "LC1D09\nSchuetz 9 A\nArtikeldaten (EWF)\nKein Symbol fuer LC1D09");
});

const found = (id: string, principle: boolean) => ({ id, principle }) as SymFound;

test("countHits counts hits of the wanted sheet kind that exist in the tree", () => {
  const known = new Set(["A", "B", "C"]);
  const hits = [found("a", false), found("b", true), found("zz", false), found("c", false)];
  assert.equal(countHits(hits, known, null), 3);
  assert.equal(countHits(hits, known, false), 2);
  assert.equal(countHits(hits, known, true), 1);
  assert.equal(countHits([], known, null), 0);
  assert.equal(countHits(null, known, null), -1, "no answer yet");
});

test("infoText: count when idle, progress and result while searching", () => {
  const base = { loaded: true, total: 120, searching: false, answered: false, hits: -1, arts: 0 };
  assert.equal(infoText({ ...base, loaded: false }), "");
  assert.equal(infoText(base), "120 Symbole");
  assert.equal(infoText({ ...base, searching: true }), "Suche …");
  assert.equal(infoText({ ...base, searching: true, answered: true, hits: 0 }), "Kein Symbol passt");
  assert.equal(infoText({ ...base, searching: true, answered: true, hits: 0, arts: 3 }), "Kein Symbol, 3 Artikel");
  assert.equal(infoText({ ...base, searching: true, answered: true, hits: 7 }), "7 Treffer");
  assert.equal(infoText({ ...base, searching: true, answered: true, hits: 7, arts: 2 }), "7 Treffer, 2 Artikel");
});

test("toggle state: flips against the default are kept, the default clears them", () => {
  assert.equal(nodeDefault(node("a", { def: false })), false);
  assert.equal(nodeDefault(node("a")), true, "no default means open");
  assert.equal(nodeDefault(symRow("s")), true);
  assert.equal(nodeDefault(undefined), true);
  const t0 = new Set<string>();
  const t1 = toggleTo(t0, "a", false, true);
  assert.deepEqual([...t1], ["a"], "closing an open-by-default node is a flip");
  assert.deepEqual([...t0], [], "the input stays untouched");
  assert.deepEqual([...toggleTo(t1, "a", true, true)], [], "back to the default clears the flip");
  assert.deepEqual([...toggleTo(t0, "b", true, false)], ["b"], "opening a closed-by-default node");
  assert.deepEqual([...flip(new Set(["a"]), "a")], []);
  assert.deepEqual([...flip(new Set(["a"]), "b")], ["a", "b"]);
});

test("open set and collapse all", () => {
  const open = new Set(["fav", "F:x", "recent"]);
  assert.deepEqual([...openTo(open, "F:y", true)], ["fav", "F:x", "recent", "F:y"]);
  assert.deepEqual([...openTo(open, "F:x", false)], ["fav", "recent"]);
  assert.equal(open.size, 3, "the input stays untouched");
  assert.deepEqual([...collapseOpen(open)], ["fav", "recent"], "favorites and recent stay open");
  assert.deepEqual([...collapseOpen(new Set(["F:x"]))], []);
  const rows = [node("a"), symRow("a|s"), node("b", { def: false }), node("c", { def: true })];
  assert.deepEqual([...collapseSearch(rows)], ["a", "c"], "only nodes that are open by default need a flip to close");
});

test("firstPick takes the first symbol or article row", () => {
  assert.equal(firstPick([node("n"), symRow("s1"), symRow("s2")]), "s1");
  assert.equal(firstPick([node("n"), article("a1"), symRow("s")]), "a1");
  assert.equal(firstPick([node("n")]), "");
  assert.equal(firstPick([]), "");
});

test("list geometry", () => {
  assert.equal(clampIndex(5, 3), 2);
  assert.equal(clampIndex(-4, 3), 0);
  assert.equal(clampIndex(1, 3), 1);
  assert.equal(clampIndex(0, 0), 0);
  // rows of 32 px, viewport 320 px (10 rows)
  assert.equal(scrollFor(2, 32, 0, 320), null, "visible");
  assert.equal(scrollFor(9, 32, 0, 320), null, "the last visible row");
  assert.equal(scrollFor(10, 32, 0, 320), 352 - 320, "one below: scroll just enough");
  assert.equal(scrollFor(1, 32, 100, 320), 32, "above: its top to the edge");
  assert.equal(scrollFor(-1, 32, 100, 320), null);
  assert.deepEqual(visibleRange(0, 320, 32, 100), [0, 14]);
  assert.deepEqual(visibleRange(3200, 320, 32, 105), [96, 105], "the end is clipped to the list");
  assert.deepEqual(visibleRange(0, 320, 32, 3), [0, 3]);
  assert.equal(pageRows(320, 32), 9);
  assert.equal(pageRows(10, 32), 1, "never less than one row");
  assert.equal(previewTop(300, 1000, 176), 292);
  assert.equal(previewTop(2, 1000, 176), 8, "not above the window");
  assert.equal(previewTop(900, 1000, 176), 1000 - 176 - 120, "not below the window");
});

const ctx = (rows: Row[], selIdx: number, o: Partial<KeyCtx> = {}): KeyCtx => ({ rows, selIdx, inInput: false, hasQuery: false, page: 5, plain: true, ...o });

test("arrow keys, paging and Home/End move the selection", () => {
  const rows = [node("a"), symRow("s1", "a"), symRow("s2", "a")];
  assert.deepEqual(keyAction("ArrowDown", ctx(rows, 0)), { t: "select", i: 1 });
  assert.deepEqual(keyAction("ArrowDown", ctx(rows, -1)), { t: "select", i: 0 }, "nothing selected: start at the top");
  assert.deepEqual(keyAction("ArrowUp", ctx(rows, 2)), { t: "select", i: 1 });
  assert.deepEqual(keyAction("ArrowUp", ctx(rows, -1)), { t: "select", i: 0 });
  assert.deepEqual(keyAction("PageDown", ctx(rows, 1)), { t: "select", i: 6 });
  assert.deepEqual(keyAction("PageUp", ctx(rows, -1)), { t: "select", i: -5 });
  assert.deepEqual(keyAction("Home", ctx(rows, 2)), { t: "select", i: 0 });
  assert.deepEqual(keyAction("End", ctx(rows, 0)), { t: "select", i: 2 });
  assert.equal(keyAction("Home", ctx(rows, 2, { inInput: true })), null, "Home and End belong to the text field");
});

test("ArrowRight opens a node or a family, else goes down", () => {
  const closed = [node("a")];
  assert.deepEqual(keyAction("ArrowRight", ctx(closed, 0)), { t: "node", key: "a", open: true });
  const open = [node("a", { open: true }), symRow("s", "a")];
  assert.deepEqual(keyAction("ArrowRight", ctx(open, 0)), { t: "select", i: 1 });
  assert.equal(keyAction("ArrowRight", ctx(open, 1)), null, "a plain symbol has nothing to open");
  assert.deepEqual(keyAction("ArrowRight", ctx([symRow("f", "", { key: "V:f", open: false, n: 2 })], 0)), { t: "family", key: "V:f" });
  assert.deepEqual(keyAction("ArrowRight", ctx([symRow("f", "", { key: "V:f", open: true, n: 2 })], 0)), { t: "select", i: 1 });
  assert.equal(keyAction("ArrowRight", ctx(closed, -1)), null, "no selection");
  assert.equal(keyAction("ArrowRight", ctx(closed, 0, { inInput: true, hasQuery: true })), null, "the cursor moves in the typed text");
  assert.deepEqual(keyAction("ArrowRight", ctx(closed, 0, { inInput: true })), { t: "node", key: "a", open: true }, "an empty field leaves the arrows to the list");
});

test("ArrowLeft closes, else goes to the parent", () => {
  const rows = [node("a", { open: true }), symRow("s", "a"), symRow("f", "a", { key: "V:f", open: true, n: 2 }), symRow("v", "f")];
  assert.deepEqual(keyAction("ArrowLeft", ctx(rows, 0)), { t: "node", key: "a", open: false });
  assert.deepEqual(keyAction("ArrowLeft", ctx(rows, 1)), { t: "select", i: 0 }, "up to the parent");
  assert.deepEqual(keyAction("ArrowLeft", ctx(rows, 2)), { t: "family", key: "V:f" }, "an open family closes first");
  assert.deepEqual(keyAction("ArrowLeft", ctx(rows, 3)), { t: "select", i: 2 });
  assert.deepEqual(keyAction("ArrowLeft", ctx([node("a")], 0)), { t: "none" }, "a closed top node: handled, nothing happens");
  assert.equal(keyAction("ArrowLeft", ctx(rows, -1)), null);
});

test("Enter acts on the selected row", () => {
  assert.deepEqual(keyAction("Enter", ctx([symRow("s")], 0)), { t: "pick" });
  assert.deepEqual(keyAction("Enter", ctx([article("a")], 0)), { t: "article" });
  assert.deepEqual(keyAction("Enter", ctx([node("n")], 0)), { t: "node", key: "n", open: true });
  assert.deepEqual(keyAction("Enter", ctx([node("n", { open: true })], 0)), { t: "node", key: "n", open: false });
  assert.deepEqual(keyAction("Enter", ctx([{ t: "info", key: "i", parent: "", depth: 0, text: "x" }], 0)), { t: "none" });
  assert.equal(keyAction("Enter", ctx([], -1)), null);
});

test("Escape clears the query first, then gives the focus back; typing in the list goes to the field", () => {
  assert.deepEqual(keyAction("Escape", ctx([], -1, { hasQuery: true })), { t: "clear" });
  assert.deepEqual(keyAction("Escape", ctx([], -1)), { t: "release" });
  assert.deepEqual(keyAction("x", ctx([], -1)), { t: "focus" });
  assert.equal(keyAction("x", ctx([], -1, { inInput: true })), null, "already in the field");
  assert.equal(keyAction("x", ctx([], -1, { plain: false })), null, "shortcuts stay shortcuts");
  assert.equal(keyAction("Shift", ctx([], -1)), null);
  assert.equal(keyAction("F2", ctx([], -1)), null);
});
