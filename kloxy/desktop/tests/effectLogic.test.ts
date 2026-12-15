// Logic of the effect dialog and the samples of the settings window (src/settings/effectLogic.ts) on the real registry.
// Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import type { EffectPreview, SettingDef } from "../src/settings/ipc.ts";
import { countText, effectRows, EFFECT_ACTIONS, gridDrawing, headline, needsAnswer, pinsDrawing, sampleDrawing, SAMPLE, sheetList, touchesSheets, wireDrawing } from "../src/settings/effectLogic.ts";

const registry: SettingDef[] = JSON.parse(readFileSync(new URL("../src-tauri/testdata/registry.json", import.meta.url), "utf8"));
const def = (key: string): SettingDef => {
  const d = registry.find((x) => x.key === key);
  assert.ok(d, key);
  return d;
};

const item = (page: number, from: string, to: string) => ({ page, objs: [page * 10], from, to });
const effect = (extra: Partial<EffectPreview> = {}): EffectPreview => ({
  touches: "tags",
  noun: ["Kennzeichen", "Kennzeichen"],
  count: 3,
  sheets: [101, 102],
  items: [item(101, "-101Q1", "-Q101.1"), item(102, "-102Q2", "-Q102.2"), item(102, "-102M2", "-M102.2")],
  ...extra,
});

test("the registry marks the settings that touch sheets, and only the project asks", () => {
  const touching = registry.filter((d) => d.touches !== null);
  assert.ok(touching.length >= 6, "the tag settings and the letter profile");
  for (const d of registry) assert.equal(d.touches !== null, d.effect === "existing_sheets", `${d.key}: the effect and its kind go together`);
  assert.equal(def("tags.pattern").touches, "tags");
  assert.equal(def("standard.tag_profile").touches, "letters");
  assert.equal(touchesSheets(def("tags.pattern"), "project"), true);
  assert.equal(touchesSheets(def("tags.pattern"), "company"), false, "a company value touches no open sheet");
  assert.equal(touchesSheets(def("standard.tag_profile"), "user"), false);
  assert.equal(touchesSheets(def("project.norm"), "project"), false, "a setting without a kind is written at once");
});

test("the dialog asks only when the change touches something that exists", () => {
  assert.equal(needsAnswer(null), false);
  assert.equal(needsAnswer(effect({ count: 0, items: [], sheets: [] })), false);
  assert.equal(needsAnswer(effect()), true);
});

test("the headline says how many things on how many sheets", () => {
  assert.equal(headline(effect()), "betrifft 3 Kennzeichen auf 2 Blättern");
  assert.equal(headline(effect({ count: 1, sheets: [105] })), "betrifft 1 Kennzeichen auf 1 Blatt");
  assert.equal(headline(effect({ sheets: [] })), "betrifft 3 Kennzeichen");
  assert.equal(countText(1, ["Klemme", "Klemmen"]), "1 Klemme");
  assert.equal(countText(212, ["Klemme", "Klemmen"]), "212 Klemmen");
});

test("the list of sheets is short and says how many more", () => {
  assert.equal(sheetList([101, 102, 104]), "101, 102, 104");
  assert.equal(sheetList(Array.from({ length: 12 }, (_, i) => 100 + i)), "100, 101, 102, 103, 104, 105, 106, 107 und 4 weitere");
});

test("the rows of the list show old and new and jump to the sheet", () => {
  const { rows, more } = effectRows(effect());
  assert.deepEqual(rows.map((r) => r.text), ["-101Q1 → -Q101.1", "-102Q2 → -Q102.2", "-102M2 → -M102.2"]);
  assert.deepEqual(rows[1].jump, { page: 102, objs: [1020] });
  assert.equal(rows[1].sheet, "Blatt 102");
  assert.equal(more, 0);
  assert.equal(new Set(rows.map((r) => r.key)).size, rows.length, "keys differ");
  const many = effect({ count: 30, items: Array.from({ length: 30 }, (_, i) => item(101, `-A${i}`, `-B${i}`)) });
  assert.deepEqual([effectRows(many).rows.length, effectRows(many).more], [8, 22]);
  assert.deepEqual([effectRows(many, 3).rows.length, effectRows(many, 3).more], [3, 27]);
  // an entry without a sheet is listed but cannot be shown
  assert.equal(effectRows(effect({ items: [item(0, "-X1", "-X2")] })).rows[0].jump, null);
});

test("the buttons keep the sheets or let them follow", () => {
  assert.deepEqual(EFFECT_ACTIONS.map((a) => [a.label, a.existing]), [["Nur für Neues", "keep"], ["Übernehmen und anwenden", "follow"]]);
});

test("the registry names the settings that have a sample, and each makes a drawing of its value", () => {
  const withSample = registry.filter((d) => d.preview !== null).map((d) => d.key);
  assert.deepEqual(withSample.sort(), ["sheet.grid", "sheet.grid_style", "standard.pin_grid", "standard.wire_width"]);
  const other = (key: string): unknown => (key === "sheet.grid" ? 10 : key === "sheet.grid_style" ? "kreuze" : null);
  for (const key of withSample) {
    const d = sampleDrawing(def(key), def(key).default, other);
    assert.ok(d, key);
    assert.ok(d.dots.length + d.crosses.length + d.lines.length + d.wires.length > 0, `${key} draws something`);
  }
  assert.equal(sampleDrawing(def("tags.pattern"), "x", other), null);
  // the grid sample needs both settings: the spacing and the form
  assert.ok(sampleDrawing(def("sheet.grid_style"), "linien", other)!.lines.length > 0, "the form row draws with the spacing of the other");
  assert.ok(sampleDrawing(def("sheet.grid"), 10, (k) => (k === "sheet.grid_style" ? "kreuze" : null))!.crosses.length > 0, "the spacing row draws with the form of the other");
});

test("the grid sample keeps its size and draws the spacing and the form", () => {
  const dots = gridDrawing(10, "punkte");
  assert.ok(dots.dots.length > 8 && dots.crosses.length === 0 && dots.lines.length === 0);
  const xs = [...new Set(dots.dots.map((p) => p[0]))].sort((a, b) => a - b);
  assert.equal(xs[1] - xs[0], 10, "one point of the sample is one point of the sheet");
  assert.ok(dots.dots.every((p) => p[0] < SAMPLE.width && p[1] < SAMPLE.height), "nothing outside the box");
  assert.ok(gridDrawing(10, "kreuze").crosses.length > 0);
  assert.ok(gridDrawing(10, "linien").lines.length > 0);
  // wider spacing, fewer marks; "like the sheet" (0) shows 10; absurd values are held in range
  assert.ok(gridDrawing(25, "punkte").dots.length < dots.dots.length);
  assert.equal(gridDrawing(0, "punkte").dots.length, dots.dots.length);
  assert.ok(gridDrawing(0.5, "punkte").dots.length <= SAMPLE.width * SAMPLE.height / 9 + 1, "the spacing is held at 3");
  assert.ok(gridDrawing(500, "punkte").dots.length <= 2, "a very wide spacing shows a few marks at most");
  assert.equal(gridDrawing("x", "irgendwas").dots.length, dots.dots.length, "anything else is the default");
});

test("the wire sample draws the width and the pin sample the grid of the pins", () => {
  assert.equal(wireDrawing(2).stroke, 2);
  assert.equal(wireDrawing(0.2).stroke, 1, "never thinner than 1");
  assert.equal(wireDrawing(40).stroke, 10, "never wider than 10");
  assert.ok(wireDrawing(2).wires.length > 0 && wireDrawing(2).lines.length === 0);
  const wide = pinsDrawing(5);
  const narrow = pinsDrawing(20);
  assert.ok(wide.dots.length > narrow.dots.length && narrow.dots.length > 0);
  assert.ok(wide.box !== null && wide.dots.every((p) => p[1] < SAMPLE.height));
});
