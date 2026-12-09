// Logic of the tab contents (src/shell/panelsLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  autoScroll,
  controllerCounts,
  controllerOf,
  countsLabel,
  dragSlot,
  dropLine,
  dropNumber,
  groupByPlant,
  ioRows,
  kindCounts,
  menuPosition,
  navKey,
  navRows,
  navTarget,
  nextSort,
  openCount,
  pagesLabel,
  parseCollapsed,
  startsChain,
} from "../src/shell/panelsLogic.ts";
import type { IoRow, NavInfo } from "../src/ipc.ts";

const nav = (key: string, o: Partial<NavInfo> = {}): NavInfo => ({ key, aks: "", title: key, state: "platziert", principle_pages: [], electrical_pages: [], channels: 0, suggest: "", anlage: "", ...o });

test("the Platz tab lists open devices first, in their order otherwise", () => {
  const list = [nav("a"), nav("b", { state: "offen" }), nav("c", { state: "abweichend" }), nav("d", { state: "offen" })];
  assert.deepEqual(navRows(list, "elektro").map((r) => r.key), ["b", "d", "a", "c"]);
  assert.deepEqual(list.map((r) => r.key), ["a", "b", "c", "d"], "the input stays untouched");
  assert.equal(openCount(list), 2);
  assert.equal(openCount([]), 0);
});

test("the Aggregate tab lists rows with principle sheets or a suggestion", () => {
  const list = [nav("a"), nav("b", { principle_pages: [3] }), nav("c", { suggest: "=A1" })];
  assert.deepEqual(navRows(list, "prinzip").map((r) => r.key), ["b", "c"]);
});

test("a row jumps to the sheet of its tab's kind first", () => {
  const r = nav("a", { principle_pages: [2], electrical_pages: [5, 6] });
  assert.equal(navTarget(r, "elektro"), 5);
  assert.equal(navTarget(r, "prinzip"), 2);
  assert.equal(navTarget(nav("b", { principle_pages: [2] }), "elektro"), 2, "falls back to the other kind");
  assert.equal(navTarget(nav("c", { electrical_pages: [7] }), "prinzip"), 7);
  assert.equal(navTarget(nav("d"), "elektro"), 0, "no sheet");
});

test("only an open device with AKS on a principle sheet starts the chain", () => {
  const open = nav("a", { state: "offen", principle_pages: [2], aks: "=A1-M1" });
  assert.equal(startsChain(open, "elektro"), true);
  assert.equal(startsChain(open, "prinzip"), false);
  assert.equal(startsChain({ ...open, state: "platziert" }, "elektro"), false);
  assert.equal(startsChain({ ...open, aks: "" }, "elektro"), false);
  assert.equal(startsChain({ ...open, principle_pages: [] }, "elektro"), false);
});

test("row labels", () => {
  assert.equal(pagesLabel([3, 5]), "B3 B5");
  assert.equal(pagesLabel([]), "");
  assert.equal(navKey({ aks: "=A1", suggest: "=A9" }), "=A1");
  assert.equal(navKey({ aks: "", suggest: "=A9" }), "=A9");
  assert.equal(navKey({ aks: "", suggest: "" }), "–");
});

test("devices group by plant, plants sorted naturally, no plant first", () => {
  const groups = groupByPlant([nav("a", { anlage: "A10" }), nav("b", { anlage: "A2" }), nav("c"), nav("d", { anlage: "A2" })]);
  assert.deepEqual(groups.map(([a, rows]) => [a, rows.map((r) => r.key)]), [["", ["c"]], ["A2", ["b", "d"]], ["A10", ["a"]]]);
  assert.deepEqual(groupByPlant([]), []);
});

const io = (controller: string, channel: IoRow["channel"], o: Partial<IoRow> = {}): IoRow => ({ anl: "A1", aggregate: "AHU", code: "T1", function: "Messwert", device: "-B1", name: "Vorlauf", page: 3, channel, controller, terminals: "1,2", ...o });

test("controller is the part before the colon", () => {
  assert.equal(controllerOf(io("-A1:DI3", "DI")), "-A1");
  assert.equal(controllerOf(io("-A1", "DI")), "-A1");
  assert.equal(controllerOf(io("", "DI")), "ohne Steuergerät");
  assert.equal(controllerOf(io(":DI3", "DI")), "ohne Steuergerät");
});

test("channels count per controller and kind, controllers sorted naturally", () => {
  const rows = [io("-A10:DI1", "DI"), io("-A2:DI1", "DI"), io("-A2:DI2", "DI"), io("-A2:AO1", "AO")];
  const counts = controllerCounts(rows);
  assert.deepEqual(counts.map(([n]) => n), ["-A2", "-A10"]);
  assert.deepEqual(counts[0][1], { DI: 2, DO: 0, AI: 0, AO: 1 });
  assert.equal(countsLabel(counts[0][1]), "2 DI, 1 AO", "kinds without channels are left out");
  assert.equal(countsLabel({ DI: 0, DO: 0, AI: 0, AO: 0 }), "");
  assert.deepEqual(controllerCounts([]), []);
  assert.equal(kindCounts(rows), "3 DI, 0 DO, 0 AI, 1 AO");
});

test("the I/O table filters by controller and text and sorts by a column", () => {
  const rows = [
    io("-A1:DI3", "DI", { name: "Frostschutz", page: 12 }),
    io("-A2:DI1", "DI", { name: "Pumpe", page: 4 }),
    io("-A1:AI1", "AI", { name: "Vorlauf", page: 3, device: "-B2" }),
    io("-A1:DI10", "DI", { name: "Brand", page: 30 }),
  ];
  const byController = { key: "controller" as const, dir: 1 as const };
  assert.deepEqual(ioRows(rows, "", "", byController).map((r) => r.controller), ["-A1:AI1", "-A1:DI3", "-A1:DI10", "-A2:DI1"], "natural order, DI3 before DI10");
  assert.deepEqual(ioRows(rows, "-A1", "", byController).map((r) => r.name), ["Vorlauf", "Frostschutz", "Brand"]);
  assert.deepEqual(ioRows(rows, "", " FROST ", byController).map((r) => r.name), ["Frostschutz"], "any field, any case");
  assert.deepEqual(ioRows(rows, "", "-b2", byController).map((r) => r.name), ["Vorlauf"]);
  assert.deepEqual(ioRows(rows, "-A2", "frost", byController), []);
  assert.deepEqual(ioRows(rows, "", "", { key: "page", dir: 1 }).map((r) => r.page), [3, 4, 12, 30], "numbers sort as numbers, not as text");
  assert.deepEqual(ioRows(rows, "", "", { key: "page", dir: -1 }).map((r) => r.page), [30, 12, 4, 3]);
  assert.deepEqual(ioRows(rows, "", "", { key: "name", dir: 1 }).map((r) => r.name), ["Brand", "Frostschutz", "Pumpe", "Vorlauf"]);
  const copy = [...rows];
  ioRows(rows, "", "", { key: "page", dir: 1 });
  assert.deepEqual(rows, copy, "the input stays untouched");
});

test("a click on a column head flips or starts ascending", () => {
  assert.deepEqual(nextSort({ key: "page", dir: 1 }, "page"), { key: "page", dir: -1 });
  assert.deepEqual(nextSort({ key: "page", dir: -1 }, "page"), { key: "page", dir: 1 });
  assert.deepEqual(nextSort({ key: "page", dir: -1 }, "name"), { key: "name", dir: 1 });
});

test("dragging a sheet: the first free number at the new place", () => {
  const nums = [1, 2, 3, 10, 11];
  assert.equal(dropNumber(nums, 2, 1), null, "just before itself");
  assert.equal(dropNumber(nums, 2, 2), null, "just after itself");
  assert.equal(dropNumber(nums, 11, 3), 4, "between 3 and 10: the first free number after 3");
  assert.equal(dropNumber(nums, 1, 5), 12, "to the end: after the last");
  assert.equal(dropNumber([1, 2, 3], 3, 0), "Vor Blatt 1 ist keine Nummer frei.", "before the first sheet there is no number below 1");
  assert.equal(dropNumber([1, 2, 3], 1, 3), 4);
  assert.equal(dropNumber([1, 2, 3, 4], 4, 1), "Zwischen Blatt 1 und 2 ist keine Nummer frei.");
  assert.equal(dropNumber([5, 6, 7], 7, 0), 1, "before the first one there is room when it does not start at 1");
  assert.equal(dropNumber([2, 3], 3, 0), 1);
  assert.equal(dropNumber([1, 3], 3, 1), null);
});

test("drag position and drop line", () => {
  assert.equal(dragSlot(4, 110, 100, 30), 4, "upper half: before the row");
  assert.equal(dragSlot(4, 120, 100, 30), 5, "lower half: after it");
  assert.equal(dragSlot(4, 115, 100, 30), 5, "the middle counts as lower");
  assert.equal(dropLine(null, 2, 5), "");
  assert.equal(dropLine({ slot: 2 }, 2, 5), "top");
  assert.equal(dropLine({ slot: 3 }, 2, 5), "", "the line above row 3 is drawn by row 3");
  assert.equal(dropLine({ slot: 6 }, 5, 5), "bottom", "after the last row");
  assert.equal(dropLine({ slot: 6 }, 4, 5), "");
});

test("auto scroll near the edges while dragging", () => {
  assert.equal(autoScroll(105, 100, 500), -16);
  assert.equal(autoScroll(123, 100, 500), -16);
  assert.equal(autoScroll(124, 100, 500), 0, "exactly 24 px from the top edge does not scroll");
  assert.equal(autoScroll(300, 100, 500), 0);
  assert.equal(autoScroll(480, 100, 500), 16);
  assert.equal(autoScroll(476, 100, 500), 0, "exactly 24 px from the bottom edge does not scroll");
  assert.equal(autoScroll(50, 100, 500), -16, "above the list");
});

test("a menu stays inside the window", () => {
  const win = { w: 1000, h: 700 };
  assert.deepEqual(menuPosition(100, 100, win), { left: 100, top: 100 });
  assert.deepEqual(menuPosition(990, 690, win), { left: 756, top: 420 }, "pushed back from the right and bottom edge");
  assert.deepEqual(menuPosition(-5, -5, win), { left: 4, top: 4 });
  assert.deepEqual(menuPosition(100, 100, { w: 100, h: 100 }), { left: 4, top: 4 }, "a window smaller than the menu");
});

test("collapsed folders come back from storage, damaged data gives none", () => {
  assert.deepEqual(parseCollapsed("[1,2,5]"), [1, 2, 5]);
  assert.deepEqual(parseCollapsed('[1,"x",null,3]'), [1, 3], "only numbers");
  assert.deepEqual(parseCollapsed(null), []);
  assert.deepEqual(parseCollapsed("not json"), []);
  assert.deepEqual(parseCollapsed("[}"), []);
});
