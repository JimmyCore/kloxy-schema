// Logic of the cabinet and macro windows (src/cabinet/cabinetLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { macroClash, macroName, mm, slots } from "../src/cabinet/cabinetLogic.ts";
import type { CabRailInfo, MacroInfo } from "../src/cabinet/ipc.ts";

const rail = (syms: number[]): CabRailInfo => ({
  index: 0,
  length_mm: 500,
  used_mm: 0,
  over: false,
  groups: syms.map((sym) => ({ sym, tag: `Q${sym}`, typ: "", width_mm: 18 })),
});

test("mm rounds to whole millimetres", () => {
  assert.equal(mm(17.6), "18 mm");
  assert.equal(mm(0), "0 mm");
});

test("slots counts the places without the selected device", () => {
  assert.equal(slots(undefined, null), 1);
  assert.equal(slots(rail([1, 2, 3]), null), 4);
  assert.equal(slots(rail([1, 2, 3]), 2), 3);
  assert.equal(slots(rail([1, 2, 3]), 99), 4);
});

test("macroName drops the argument separators and trims", () => {
  assert.equal(macroName("  Motor; abgang=3 kW "), "Motor abgang3 kW");
  assert.equal(macroName(";="), "");
});

test("macroClash compares kind and name in any case", () => {
  const list: MacroInfo[] = [
    { name: "Motorabgang", kind: "makro", file: "a", bytes: 1 },
    { name: "Netz A", kind: "netz", file: "b", bytes: 1 },
  ];
  assert.equal(macroClash(list, "makro", "motorabgang"), true);
  assert.equal(macroClash(list, "netz", "motorabgang"), false);
  assert.equal(macroClash(list, "netz", "NETZ A"), true);
  assert.equal(macroClash([], "makro", "x"), false);
});
