// Logic of the inspector (src/shell/inspector/inspectorLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  clamp,
  inspectorPage,
  coilText,
  linkTarget,
  connTip,
  dragStart,
  dragValue,
  fieldTip,
  fieldValue,
  fillIsColor,
  fillModeOn,
  fmt,
  headSub,
  selectionSummary,
  headTitle,
  isCustomDash,
  isMonoField,
  parseNumberInput,
  pinRows,
  positionArg,
  positionOf,
  selSig,
  sheetLine,
  sheetWhere,
  shownNumber,
  sizeArg,
  styleArg,
  textArg,
} from "../src/shell/inspector/inspectorLogic.ts";

test("fmt rounds and drops trailing zeros", () => {
  assert.equal(fmt(1.5, 2), "1.5");
  assert.equal(fmt(2, 2), "2");
  assert.equal(fmt(1.005, 1), "1");
  assert.equal(fmt(-0.001, 2), "0");
  assert.equal(fmt(10, 0), "10");
  assert.equal(fmt(-12.3456, 4), "-12.3456");
});

test("shownNumber is empty for mixed values", () => {
  assert.equal(shownNumber(3.25, 2), "3.25");
  assert.equal(shownNumber(3.25, 2, true), "");
});

test("clamp keeps the value inside the limits", () => {
  assert.equal(clamp(5, 0, 3), 3);
  assert.equal(clamp(-5, 0, 3), 0);
  assert.equal(clamp(2, 0, 3), 2);
});

test("parseNumberInput commits changed numbers only", () => {
  assert.equal(parseNumberInput(" 4,5 ", 2, 0, 10, "3"), 4.5);
  assert.equal(parseNumberInput("20", 2, 0, 10, "3"), 10);
  assert.equal(parseNumberInput("-4", 2, 0, 10, "3"), 0);
  assert.equal(parseNumberInput("3.0", 2, 0, 10, "3"), null);
  assert.equal(parseNumberInput("abc", 2, 0, 10, "3"), null);
  assert.equal(parseNumberInput("", 2, 0, 10, "3"), null);
});

test("drag value follows the pointer, shift is ten times faster", () => {
  assert.equal(dragStart(Number.NaN), 0);
  assert.equal(dragStart(7), 7);
  assert.equal(dragValue(10, 4, 0.5, false, -100, 100), 12);
  assert.equal(dragValue(10, 4, 0.5, true, -100, 100), 30);
  assert.equal(dragValue(10, 400, 0.5, false, -100, 100), 100);
  assert.equal(dragValue(10, -400, 0.5, false, 1, 100), 1);
});

test("command arguments carry the selection signature and sorted ids", () => {
  assert.equal(selSig({ page: 3, sel: [9, 2, 11] }), "obj=2,9,11;seite=3");
  assert.equal(textArg(12, 3, "a\nb"), "12;seite=3\na\nb");
  assert.equal(styleArg({ page: 3, sel: [5] }, "lsize", "1.5"), "obj=5;seite=3;attr=lsize;wert=1.5");
  assert.equal(styleArg({ page: 3, sel: [5] }, "fkind", 8), "obj=5;seite=3;attr=fkind;wert=8");
  assert.equal(sizeArg(7, 2, "b", 12.34567), "obj=7;seite=2;b=12.3457");
  assert.equal(sizeArg(7, 2, "h", 4), "obj=7;seite=2;h=4");
});

test("position comes from the point, else the outline", () => {
  assert.deepEqual(positionOf({ bbox: [1, 2, 5, 6], point: null }), { x: 1, y: 2 });
  assert.deepEqual(positionOf({ bbox: [1, 2, 5, 6], point: [3, 4] }), { x: 3, y: 4 });
  assert.deepEqual(positionOf({ bbox: null, point: null }), { x: 0, y: 0 });
});

test("position argument shifts a point to its outline corner", () => {
  const sheet = { page: 1, sel: [4], bbox: [10, 20, 30, 40] as [number, number, number, number], point: null };
  assert.equal(positionArg(sheet, 5, undefined), "obj=4;seite=1;x=5");
  assert.equal(positionArg(sheet, undefined, 7.5), "obj=4;seite=1;y=7.5");
  assert.equal(positionArg(sheet, 1, 2), "obj=4;seite=1;x=1;y=2");
  const point = { ...sheet, point: [12, 22] as [number, number] };
  assert.equal(positionArg(point, 100, 200), "obj=4;seite=1;x=98;y=198");
  assert.equal(positionArg({ ...sheet, bbox: null }, 1, 1), null);
});

test("device fields: tag in one line, tips and mono flags", () => {
  assert.equal(fieldValue("Kennzeichen", "-K1\nx"), "-K1 x");
  assert.equal(fieldValue("Ort", "a\nb"), "a\nb");
  assert.equal(fieldTip("Kennzeichen"), "z. B. -K1");
  assert.equal(fieldTip("Ort"), "z. B. +E2");
  assert.equal(fieldTip("Funktion"), undefined);
  assert.equal(isMonoField("Verweislage"), true);
  assert.equal(isMonoField("Funktion"), false);
});

test("coil text", () => {
  assert.equal(coilText({ Ok: "K1:3" }), "K1:3");
  assert.equal(coilText({ Err: [] }), "keine");
});

test("pin rows pair the connections", () => {
  const pins = [1, 2, 3, 4, 5].map((obj) => ({ obj, text: String(obj) }));
  const rows = pinRows(pins);
  assert.deepEqual(rows.map((r) => [r.first, r.label, r.pins.map((p) => p.obj)]), [
    [0, "1, 2", [1, 2]],
    [2, "3, 4", [3, 4]],
    [4, "5", [5]],
  ]);
  assert.deepEqual(pinRows([]), []);
});

test("fill modes: colour covers everything but none and white", () => {
  assert.equal(fillIsColor(null), false);
  assert.equal(fillIsColor(0), false);
  assert.equal(fillIsColor(8), false);
  assert.equal(fillIsColor(3), true);
  assert.equal(fillModeOn(1, 3), true);
  assert.equal(fillModeOn(1, 8), false);
  assert.equal(fillModeOn(0, 0), true);
  assert.equal(fillModeOn(8, 8), true);
  assert.equal(fillModeOn(0, null), false);
});

test("custom dash is a set type outside the palette", () => {
  const dashes: [string, string][] = [["0", "Voll"], ["1", "Strich"]];
  assert.equal(isCustomDash(null, dashes), false);
  assert.equal(isCustomDash("1", dashes), false);
  assert.equal(isCustomDash("7", dashes), true);
});

test("header texts", () => {
  assert.equal(headTitle("-K1", 1), "-K1");
  assert.equal(headTitle(undefined, 1), "1 Objekt");
  assert.equal(headTitle(undefined, 4), "4 Objekte");
  assert.equal(headSub("Schütz, 3 Pole", 5), "Schütz, 3 Pole, Blatt 5");
  assert.equal(headSub(undefined, 5), "Blatt 5");
  assert.equal(headSub("", 5), "Blatt 5");
});

test("sheet bar texts", () => {
  assert.equal(sheetWhere(null), "");
  assert.equal(sheetWhere({ anl: "A1", ort: "E2" }), "=A1 +E2");
  assert.equal(sheetWhere({ anl: "", ort: "E2" }), "+E2");
  assert.equal(sheetWhere({ anl: "", ort: "" }), "");
  assert.equal(sheetLine("Einspeisung", "=A1"), "Einspeisung, =A1");
  assert.equal(sheetLine("", "=A1"), "=A1");
  assert.equal(sheetLine("", ""), "");
});

test("a connection's tip says what it is and where it comes from", () => {
  const c = { name: "14", at: [], role: "Schliesser", option: "Störmeldung", drawn_only: false, estimated: true };
  assert.equal(connTip(c), "Anschluss 14, Schliesser, Option Störmeldung, geschätzt");
  assert.equal(connTip({ ...c, role: "", option: "", estimated: false, drawn_only: true }), "Anschluss 14, nicht im Gerätetyp");
});

test("a tag typed at a part symbol links it to a device it can join", () => {
  const v = { tag: "", conns: [], offer: ["-101X1", "-102Q4"], part: true, terminal: "FEX007" };
  assert.equal(linkTarget(v, "Kennzeichen", "101x1"), "-101X1");
  assert.equal(linkTarget(v, "Kennzeichen", " -102Q4 "), "-102Q4");
  assert.equal(linkTarget(v, "Kennzeichen", "-ZZ9"), null, "no such device: the text is set as typed");
  assert.equal(linkTarget(v, "Bezeichnung", "-101X1"), null, "only the tag field");
  assert.equal(linkTarget({ ...v, part: false }, "Kennzeichen", "-101X1"), null, "a main symbol is renamed, not linked");
  assert.equal(linkTarget(null, "Kennzeichen", "-101X1"), null);
});

test("inspector rows stay bounded and reachable after shrinking a large selection", () => {
  const first = inspectorPage(501, 0);
  const end = inspectorPage(501, first.last);
  assert.equal(first.start, 0);
  assert.equal(first.end, inspectorPage(501, 1).start);
  assert.equal(end.end, 501);
  assert.ok(end.end - end.start <= first.end);
  assert.deepEqual(inspectorPage(5, first.last), { index: 0, last: 0, start: 0, end: 5 });
});

test("selection summary bounds objects, connections and page references", () => {
  const at = Array.from({length: 5}, (_, page) => ({ label: "", page, sym: 1, here: false }));
  const conns = Array.from({length: 17}, (_, i) => ({name: "X" + i, at, role: "", option: "", drawn_only: false, estimated: true}));
  const lines = selectionSummary({sel: Array.from({length: 20}, (_, i) => i), wire: null}, conns);
  assert.equal(lines[1], "Weitere Objekte: 4");
  assert.equal(lines[2], "X0 (geschätzt) · Blatt 0, 1, 2, 3 …");
  assert.equal(lines.at(-1), "Weitere Anschlüsse: 1");
  assert.equal(lines.length, 19);
});
