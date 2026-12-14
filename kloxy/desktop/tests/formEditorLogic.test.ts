// Logic of the form editor dialogs (src/project/formEditorLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { areaRow, areasOf, defaultPreset, filterFields, pathCount } from "../src/project/formEditorLogic.ts";

const fields = [
  { code: "Pge_num", label: "Blattnummer", group: "Blatt" },
  { code: "kx:document.dcc", label: "Dokument: DCC", group: "Daten" },
  { code: "kx:project.client.company.name", label: "Projekt, Bauherr, Firma: Name", group: "Daten" },
];

test("the field list finds a field by every word of the search", () => {
  assert.deepEqual(filterFields(fields, "").length, 3);
  assert.deepEqual(filterFields(fields, "dcc").map((f) => f.code), ["kx:document.dcc"]);
  assert.deepEqual(filterFields(fields, "bauherr name").map((f) => f.code), ["kx:project.client.company.name"]);
  assert.deepEqual(filterFields(fields, "blatt nummer").map((f) => f.code), ["Pge_num"]);
  assert.deepEqual(filterFields(fields, "blatt dcc"), []);
});

test("a path grid has 1 to 40 paths and presets start where the paper suggests", () => {
  assert.equal(pathCount("10"), 10);
  assert.equal(pathCount("0"), null);
  assert.equal(pathCount("4.5"), null);
  assert.deepEqual(defaultPreset("a4_portrait"), { paper: "a4_portrait", title: "Block", first: 1, count: 4 });
  assert.equal(defaultPreset("a3_landscape").count, 10);
});

test("list areas come from their rows, bound to a list or to every list", () => {
  const rows = [
    { x0: "60", y0: "200", x1: "1620", y1: "1100", row: "12,5", list: "" },
    { x0: "60", y0: "200", x1: "800", y1: "1100", row: "14", list: "klemmen" },
  ];
  const areas = areasOf(rows);
  assert.ok(Array.isArray(areas));
  assert.deepEqual(areas[0].area.rect, [60, 200, 1620, 1100]);
  assert.equal(areas[0].area.row_height, 12.5);
  assert.equal(areas[0].lists, undefined);
  assert.deepEqual(areas[1].lists, ["klemmen"]);
  assert.deepEqual(areaRow(areas[1]), { ...rows[1], row: "14" });
  assert.equal(areasOf([{ ...rows[0], x1: "10" }]), "Fläche 1: rechts und oben müssen grösser sein als links und unten.");
});
