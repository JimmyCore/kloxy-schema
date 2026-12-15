// The list grid (src/lists/gridLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { bounds, cellKind, colWidths, copyText, findCells, keepRange, moveCursor, nextSort, objectsText, rangeRefs, rowKey, stepHit, touchText, writableRow, visibleRows, wholeView, windowRows, type GridData } from "../src/lists/gridLogic.ts";
import { listFor, listTitle, LISTS } from "../src/lists/listKinds.ts";

const data = (rows: string[][], syms: number[][] = rows.map((_, i) => [i + 1])): GridData => ({
  headers: ["Leiste", "Klemme", "Ziel"],
  rows,
  refs: syms.map((s) => ({ syms: s, page: 1 })),
  edit: [null, { field: "number" }, null],
});

const terminals = data([
  ["-X1", "10", "-K1"],
  ["-X1", "2", "-K2"],
  ["-X2", "1", ""],
  ["-X1", "1", "-K1"],
]);

test("rows are filtered per column and sorted naturally, the list order breaks ties", () => {
  assert.deepEqual(visibleRows(terminals.rows, [], null), [0, 1, 2, 3]);
  assert.deepEqual(visibleRows(terminals.rows, ["x1"], null), [0, 1, 3]);
  assert.deepEqual(visibleRows(terminals.rows, ["x1", "", "k1"], null), [0, 3]);
  assert.deepEqual(visibleRows(terminals.rows, [], { col: 1, up: true }), [2, 3, 1, 0], "1, 1, 2, 10");
  assert.deepEqual(visibleRows(terminals.rows, [], { col: 1, up: false }), [0, 1, 2, 3]);
  assert.deepEqual(nextSort(null, 1), { col: 1, up: true });
  assert.deepEqual(nextSort({ col: 1, up: true }, 1), { col: 1, up: false });
  assert.equal(nextSort({ col: 1, up: false }, 1), null);
  assert.deepEqual(nextSort({ col: 1, up: false }, 2), { col: 2, up: true });
});

test("find gives the cells of the shown rows and steps through them in a circle", () => {
  const shown = visibleRows(terminals.rows, [], null);
  assert.deepEqual(findCells(terminals.rows, shown, "k1"), [{ row: 0, col: 2 }, { row: 3, col: 2 }]);
  assert.deepEqual(findCells(terminals.rows, shown, " "), []);
  assert.equal(stepHit(0, -1), -1);
  assert.equal(stepHit(3, -1), 0);
  assert.equal(stepHit(3, 2), 0);
  assert.equal(stepHit(3, 0, true), 2);
});

test("copying gives text for Excel, with the headers when asked", () => {
  const shown = [0, 1, 2, 3];
  const r = { anchor: { row: 1, col: 2 }, cursor: { row: 0, col: 1 } };
  assert.deepEqual(bounds(r), { top: 0, bottom: 1, left: 1, right: 2 });
  assert.equal(copyText(terminals, shown, r), "10\t-K1\r\n2\t-K2");
  assert.equal(copyText(terminals, shown, r, true), "Klemme\tZiel\r\n10\t-K1\r\n2\t-K2");
  const odd = data([["a\tb", 'sagt "ja"', "x\ny"]]);
  assert.equal(copyText(odd, [0], wholeView(odd, [0])), '"a\tb"\t"sagt ""ja"""\t"x\ny"');
});

test("the keyboard moves the cursor inside the grid, Shift keeps the anchor", () => {
  const r = { anchor: { row: 2, col: 1 }, cursor: { row: 2, col: 1 } };
  const plain = { shift: false, ctrl: false };
  assert.deepEqual(moveCursor(r, "ArrowDown", 4, 3, 10, plain).cursor, { row: 3, col: 1 });
  assert.deepEqual(moveCursor(r, "ArrowDown", 3, 3, 10, plain).cursor, { row: 2, col: 1 }, "not past the last row");
  assert.deepEqual(moveCursor(r, "ArrowUp", 4, 3, 10, { shift: false, ctrl: true }).cursor, { row: 0, col: 1 });
  const s = moveCursor(r, "ArrowRight", 4, 3, 10, { shift: true, ctrl: false });
  assert.deepEqual(s, { anchor: { row: 2, col: 1 }, cursor: { row: 2, col: 2 } });
  assert.deepEqual(moveCursor(r, "End", 4, 3, 10, { shift: false, ctrl: true }).cursor, { row: 3, col: 2 });
  assert.equal(moveCursor(r, "x", 4, 3, 10, plain), r);
});

test("the choice stays on the same devices when the list is read again", () => {
  const before = data([["-X1", "1", ""], ["-X1", "2", ""]], [[11], [12]]);
  // a wire was drawn: a new terminal comes first, the targets change
  const after = data([["-X1", "0", ""], ["-X1", "1", "-K1"], ["-X1", "2", ""]], [[10], [11], [12]]);
  const r = { anchor: { row: 1, col: 2 }, cursor: { row: 1, col: 2 } };
  assert.deepEqual(keepRange(before, [0, 1], r, after, [0, 1, 2]), { anchor: { row: 2, col: 2 }, cursor: { row: 2, col: 2 } });
  assert.equal(keepRange(before, [0, 1], r, data([["-X1", "1", ""]], [[11]]), [0]), null, "the row is gone");
  assert.equal(rowKey(data([["a", "b", "c"]], [[]]), 0), "ta\u0001b\u0001c", "rows without devices by their text");
});

test("bound and derived columns, and the rows to draw", () => {
  assert.equal(cellKind(terminals, 1), "bound");
  assert.equal(cellKind(terminals, 2), "derived");
  assert.deepEqual(windowRows(0, 220, 22, 1000), { from: 0, to: 18 });
  assert.deepEqual(windowRows(2200, 220, 22, 105), { from: 92, to: 105 });
});

test("column widths follow the definition within limits", () => {
  assert.deepEqual(colWidths([3, 0.5, 20], 4), [144, 64, 420, 120]);
});

test("every shipped list definition opens from the menu, with its title", () => {
  const here = dirname(fileURLToPath(import.meta.url));
  const shipped = JSON.parse(readFileSync(join(here, "../../crates/kxdocs/src/lists/shipped.json"), "utf8")) as { id: string; title: string }[];
  assert.deepEqual(new Map(LISTS.map((l) => [l.id, l.title])), new Map(shipped.map((d) => [d.id, d.title])));
  assert.equal(listTitle("kabel"), "Kabelliste");
  assert.equal(listFor("stueck", "kabel"), "stueck");
  assert.equal(listFor("liste-x", "kabel"), "kabel");
  assert.equal(listFor(undefined, undefined), "klemmen");
});

test("deleting rows takes the cables of the chosen rows once and names what goes along", () => {
  const d = data([["-W1"], ["-W2"], ["-K1"]]);
  d.refs[0].tag = { cable: 1 };
  d.refs[1].tag = { cable: 2 };
  const refs = rangeRefs(d, [2, 1, 0], { anchor: { row: 0, col: 0 }, cursor: { row: 2, col: 0 } });
  assert.deepEqual(refs.map((r) => r.tag), [{ cable: 2 }, { cable: 1 }], "a row without a cable is left out");
  assert.equal(touchText([{ tag: "W2", symbols: ["104.2"], cores: ["104.2", "104.3"] }, { tag: "W9", symbols: [], cores: [] }]), "Kabel löschen: -W2 mit Kabelsymbol 104.2 und 2 Adern; -W9 (ohne Symbol)?");
});

test("rows of project articles and data points are written and deleted through their objects", () => {
  const d = data([["PG16"], ["Kabelbinder"], ["-K1"]], [[], [], [3]]);
  d.refs[0].objects = ["project_article:1"];
  d.refs[1].objects = ["project_article:2"];
  assert.ok(writableRow(d.refs[0]), "an object without a symbol can be written");
  assert.ok(!writableRow({ syms: [], page: 0 }));
  const refs = rangeRefs(d, [0, 1, 2], { anchor: { row: 0, col: 0 }, cursor: { row: 2, col: 0 } });
  assert.deepEqual(refs.map((r) => r.objects), [["project_article:1"], ["project_article:2"]], "a drawn device is no row of its own");
  assert.equal(objectsText([{ tag: "Projektartikel «Ersatzteil PG16»" }]), "Löschen: Projektartikel «Ersatzteil PG16»?");
});
