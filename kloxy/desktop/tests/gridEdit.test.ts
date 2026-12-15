// Editing in the list grid (src/lists/gridEdit.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import type { GridData } from "../src/lists/gridLogic.ts";

register("./tsResolve.mjs", import.meta.url);
const { blockMarks, clear, devicesTouched, fillDown, grouped, parseTsv, paste, replace, toCells, typeIn, without } = await import("../src/lists/gridEdit.ts");

// a device list: tag (derived), article (bound), description (bound); the last row stands for two devices
const devices: GridData = {
  headers: ["Kennzeichen", "Artikel", "Bezeichnung"],
  rows: [
    ["-K1", "A-1", "Schütz"],
    ["-K2", "A-1", ""],
    ["-K3", "", "Relais"],
    ["-F1", "B-2", "Sicherung"],
  ],
  refs: [
    { syms: [1], page: 1 },
    { syms: [2], page: 1 },
    { syms: [3], page: 2 },
    { syms: [4, 5], page: 2 },
  ],
  edit: [null, "typ", "bezeichnung"],
};
const shown = [0, 1, 2, 3];
const at = (row: number, col: number) => ({ row, col });

test("text from Excel is split into rows and cells, quoted cells keep tabs and breaks", () => {
  assert.deepEqual(parseTsv("a\tb\r\nc\td\r\n"), [["a", "b"], ["c", "d"]]);
  assert.deepEqual(parseTsv("x"), [["x"]]);
  assert.deepEqual(parseTsv('"a\tb"\t"sagt ""ja"""\n"x\ny"\tz'), [["a\tb", 'sagt "ja"'], ["x\ny", "z"]]);
  assert.deepEqual(parseTsv("a\t\tc"), [["a", "", "c"]]);
});

test("typing writes one bound cell; a derived cell or an unchanged value writes nothing", () => {
  assert.deepEqual(typeIn(devices, shown, 2, 1, " C-3 ").writes, [{ at: 2, col: 1, field: "typ", syms: [3], value: "C-3" }]);
  assert.deepEqual(typeIn(devices, shown, 0, 1, "A-1"), { writes: [], blocked: [] });
  const p = typeIn(devices, shown, 0, 0, "-K9");
  assert.equal(p.writes.length, 0);
  assert.match(p.blocked[0].reason, /Kennzeichen.*Schema/);
});

test("a block from Excel goes in from the top left cell, a single value fills the range", () => {
  const block = paste(devices, shown, { anchor: at(0, 1), cursor: at(0, 1) }, "X-1\tneu\r\nX-2\tauch\r\n");
  assert.deepEqual(block.writes.map((w) => [w.at, w.col, w.value]), [[0, 1, "X-1"], [0, 2, "neu"], [1, 1, "X-2"], [1, 2, "auch"]]);
  assert.deepEqual(block.blocked, []);
  const one = paste(devices, shown, { anchor: at(0, 1), cursor: at(3, 1) }, "Z-9");
  assert.deepEqual(one.writes.map((w) => w.at), [0, 1, 2, 3]);
  // too far right: the tag column is derived, past the last column nothing
  const wide = paste(devices, shown, { anchor: at(3, 0), cursor: at(3, 0) }, "a\tb\tc\td\ne\tf");
  assert.equal(wide.blocked.length, 1, "only the tag cell; the row below the view and the column past the end are cut");
  assert.deepEqual(wide.writes.map((w) => [w.at, w.col]), [[3, 1], [3, 2]]);
});

test("fill down, clear and replace write only bound cells that change", () => {
  const f = fillDown(devices, shown, { anchor: at(0, 1), cursor: at(3, 2) });
  assert.deepEqual(f.writes.map((w) => [w.at, w.col, w.value]), [[2, 1, "A-1"], [3, 1, "A-1"], [1, 2, "Schütz"], [2, 2, "Schütz"], [3, 2, "Schütz"]]);
  const c = clear(devices, shown, { anchor: at(0, 0), cursor: at(1, 2) });
  assert.deepEqual(c.writes.map((w) => [w.at, w.col]), [[0, 1], [0, 2], [1, 1]]);
  assert.deepEqual(c.blocked, [], "clearing skips derived columns");
  const r = replace(devices, shown, "a-", "AX-", null);
  assert.deepEqual(r.writes.map((w) => [w.at, w.value]), [[0, "AX-1"], [1, "AX-1"]]);
  assert.deepEqual(replace(devices, shown, "", "x", null).writes, []);
  assert.deepEqual(replace(devices, shown, "(", "x", null).writes, [], "special characters are text");
});

test("a grouped row says how many devices it touches, blocked cells are marked", () => {
  const p = paste(devices, shown, { anchor: at(2, 1), cursor: at(3, 1) }, "N-1");
  assert.ok(grouped(p));
  assert.equal(devicesTouched(p), 3);
  assert.ok(!grouped(typeIn(devices, shown, 0, 2, "x")));
  assert.equal(blockMarks([{ at: 1, col: 0, reason: "nein" }]).get("1:0"), "nein");
  // the core answers by index into the cells sent; only the valid ones is the plan without them
  assert.deepEqual(toCells(p)[1], { field: "typ", syms: [4, 5], value: "N-1" });
  assert.deepEqual(without(p, new Set([0])).writes.map((w) => w.at), [3]);
});

test("a cable row without a symbol is written through its cable; a row of nothing is blocked", () => {
  const cables: GridData = {
    headers: ["Kennzeichen", "Länge"],
    rows: [["-W1", "12"], ["-W2", ""], ["", ""]],
    refs: [{ syms: [], page: 0, tag: { cable: 14 } }, { syms: [7], page: 3, tag: { cable: 17 } }, { syms: [], page: 0 }],
    edit: [null, "cable_length"],
  };
  const p = paste(cables, [0, 1, 2], { anchor: at(0, 1), cursor: at(2, 1) }, "20");
  assert.deepEqual(p.writes, [
    { at: 0, col: 1, field: "cable_length", syms: [], tag: { cable: 14 }, value: "20" },
    { at: 1, col: 1, field: "cable_length", syms: [7], tag: { cable: 17 }, value: "20" },
  ]);
  assert.deepEqual(p.blocked, [{ at: 2, col: 1, reason: "Diese Zeile zeigt auf kein Gerät." }]);
  assert.deepEqual(toCells(p)[0], { field: "cable_length", syms: [], tag: { cable: 14 }, value: "20" });
});

test("a connection row is written through its wire pieces and sheet", () => {
  const cons: GridData = {
    headers: ["Von", "Adern"],
    rows: [["-X1:1", ""]],
    refs: [{ syms: [], page: 12, wires: [40, 41] }],
    edit: [null, "core"],
  };
  const p = typeIn(cons, [0], 0, 1, "-W1:3");
  assert.deepEqual(toCells(p), [{ field: "core", syms: [], wires: [40, 41], page: 12, value: "-W1:3" }]);
});

test("a row of the project file is written through its objects", () => {
  const points: GridData = {
    headers: ["Datenpunkt", "Text"],
    rows: [["X01", ""]],
    refs: [{ syms: [], page: 0, objects: ["data_point:4"] }],
    edit: [null, "text"],
  };
  const p = typeIn(points, [0], 0, 1, "Vorlauf");
  assert.deepEqual(toCells(p), [{ field: "text", syms: [], objects: ["data_point:4"], value: "Vorlauf" }]);
});
