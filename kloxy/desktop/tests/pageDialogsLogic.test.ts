// Logic of the sheet dialogs (src/project/pageDialogsLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  base,
  formArg,
  formValues,
  insertDisabled,
  moveDisabled,
  newProjectDisabled,
  newTextInvalid,
  num,
  parsePages,
  removeLabel,
  removeSummary,
  sheetAfterRemove,
  splitPages,
  swapLines,
  swapSummary,
  textArg,
  textSize,
} from "../src/project/pageDialogsLogic.ts";
import type { FormField } from "../src/state.ts";

const pages = [1, 2, 3, 10].map((n) => ({ num: n, title: `Blatt ${n}` }));

test("sheet numbers are digits only", () => {
  assert.equal(num("12"), 12);
  assert.equal(num(" 7 "), 7);
  assert.ok(isNaN(num("")));
  assert.ok(isNaN(num("1a")));
  assert.ok(isNaN(num("-3")));
});

test("path display shows the last two parts", () => {
  assert.equal(base("C:\\a\\b\\c.ewf"), "b\\c.ewf");
  assert.equal(base("/a/b/c"), "b\\c");
  assert.equal(base(""), "Nicht gewählt");
});

test("page lists and ranges", () => {
  assert.deepEqual(parsePages("3"), [3]);
  assert.deepEqual(parsePages("3, 140-142"), [3, 140, 141, 142]);
  assert.deepEqual(parsePages("1-3;3 5"), [1, 2, 3, 5]);
  assert.deepEqual(parsePages("2–4"), [2, 3, 4]);
  // spaces around the dash split the range into separate parts
  assert.equal(parsePages("2 – 4"), null);
  assert.equal(parsePages(""), null);
  assert.equal(parsePages("a"), null);
  assert.equal(parsePages("5-3"), null);
  assert.equal(parsePages("1-999"), null);
});

test("dialog buttons are disabled until the input is usable", () => {
  assert.equal(moveDisabled("5", 3), false);
  assert.equal(moveDisabled("3", 3), true);
  assert.equal(moveDisabled("x", 3), true);
  assert.equal(insertDisabled("5", "C:\\p", 2), false);
  assert.equal(insertDisabled("5", "", 2), true);
  assert.equal(insertDisabled("5", "C:\\p", 0), true);
  assert.equal(insertDisabled("", "C:\\p", 2), true);
  assert.equal(newProjectDisabled("N", "f", "t", "x"), false);
  assert.equal(newProjectDisabled("  ", "f", "t", "x"), true);
  assert.equal(newProjectDisabled("N", "", "t", "x"), true);
  assert.equal(newProjectDisabled("N", "f", "t", ""), true);
  assert.equal(newProjectDisabled("N", "f", "", "", "kloxy"), false);
  assert.equal(newProjectDisabled("N", "f", "", "", "ewf"), true);
  assert.equal(newProjectDisabled("N", "f", "", "", ""), true);
});

test("remove splits known and missing sheets", () => {
  assert.deepEqual(splitPages([1, 4, 10], pages), { known: [1, 10], missing: [4] });
  assert.deepEqual(splitPages(null, pages), { known: [], missing: [] });
});

test("remove summary", () => {
  assert.equal(removeSummary(null, [], [], pages), "Nummern mit Komma, Bereiche mit Bindestrich");
  assert.equal(removeSummary([2], [2], [], pages), "2 Blatt 2");
  assert.equal(removeSummary([1, 2], [1, 2], [], pages), "2 Blätter");
  assert.equal(removeSummary([1, 2, 7, 8], [1, 2], [7, 8], pages), "2 Blätter, 7, 8 gibt es nicht");
  assert.equal(removeSummary([1, 7], [1], [7], pages), "1 Blatt 1");
  assert.equal(removeSummary([7], [], [7], pages), "0 Blätter, 7 gibt es nicht");
  assert.equal(removeLabel(1), "Entfernen");
  assert.equal(removeLabel(0), "Entfernen");
  assert.equal(removeLabel(3), "3 Blätter entfernen");
});

test("sheet to show after removing", () => {
  assert.equal(sheetAfterRemove([{ num: 1 }, { num: 5 }, { num: 9 }], 3), 5);
  assert.equal(sheetAfterRemove([{ num: 1 }, { num: 2 }], 7), 2);
  assert.equal(sheetAfterRemove([], 7), 0);
});

test("text size and validity", () => {
  assert.equal(textSize("12"), 12);
  assert.equal(textSize("3,5"), 3.5);
  assert.ok(isNaN(textSize("x")));
  assert.equal(newTextInvalid("Hallo", 12), false);
  assert.equal(newTextInvalid("  ", 12), true);
  assert.equal(newTextInvalid("a", 3.9), true);
  assert.equal(newTextInvalid("a", 4), false);
  assert.equal(newTextInvalid("a", 72), false);
  assert.equal(newTextInvalid("a", 73), true);
  assert.equal(newTextInvalid("a", NaN), true);
  assert.equal(textArg(12, "a\nb"), "12\na\nb");
});

const fields: FormField[] = [
  { key: "name", label: "Name", kind: "text", value: "x" },
  { key: "n", label: "N", kind: "number", value: "" },
  { key: "ok", label: "Ok", kind: "check", value: "ja" },
  { key: "off", label: "Off", kind: "check", value: "" },
  { key: "mode", label: "Mode", kind: "select", value: "entfernen", bare: true },
];

test("form values and argument", () => {
  assert.deepEqual(formValues(fields), { name: "x", n: "", ok: "ja", off: "", mode: "entfernen" });
  assert.equal(formArg(fields, formValues(fields)), "name=x;ok=ja;entfernen");
  assert.equal(formArg(fields, { name: " a;b ", n: "5" }), "name=a,b;n=5");
  assert.equal(formArg([], {}), "");
});

test("the form change lists only the sheets it changes and sums up what follows", () => {
  const moved = { symbol: 1, tag: "-K1", from: "5.1", to: "5.0" };
  const sheets = [
    { page: 5, outside: [], moved: [moved, moved], references: 3 },
    { page: 6, outside: [9], moved: [], references: 0 },
    { page: 7, outside: [], moved: [], references: 0 },
  ];
  assert.deepEqual(swapLines(sheets), ["Blatt 5: 2 Geräte in anderem Pfad", "Blatt 6: 1 ausserhalb der Zeichenfläche"]);
  assert.equal(swapSummary(sheets), "2 Geräte wechseln den Pfad, 3 Verweise folgen, 1 Element liegt ausserhalb.");
  assert.equal(swapSummary([sheets[2]]), "Das Blatt behält seine Pfade.");
});
