// The properties of a project article or data point from a list (src/lists/objectForm.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { choiceValues, fieldCell, oneObject } from "../src/lists/objectForm.ts";
import type { ObjectField } from "../src/project/ipc.ts";

test("the properties open for exactly one object of the project file", () => {
  assert.equal(oneObject([{ syms: [], page: 0, objects: ["data_point:3"] }, { syms: [], page: 0, objects: ["data_point:3"] }]), "data_point:3");
  assert.equal(oneObject([{ syms: [], page: 0, objects: ["data_point:3"] }, { syms: [], page: 0, objects: ["data_point:4"] }]), null);
  assert.equal(oneObject([{ syms: [1], page: 101 }]), null, "a drawn row has no object");
});

test("a field is set like a cell of the list, and only when it changes", () => {
  const f: ObjectField = { field: "signal", label: "Signal", value: "Pt1000", choices: [] };
  assert.equal(fieldCell("data_point:3", f, " Pt1000 "), null);
  assert.deepEqual(fieldCell("data_point:3", f, "0-10V"), { field: "signal", syms: [], value: "0-10V", objects: ["data_point:3"] });
});

test("plant and cabinet may be left empty, other choices may not", () => {
  const plant: ObjectField = { field: "plant", label: "Anlage", value: "H12", choices: ["H12", "L01"] };
  assert.deepEqual(choiceValues(plant), ["", "H12", "L01"]);
  const fn: ObjectField = { field: "function", label: "Funktion", value: "Schaltbefehl", choices: ["Alarm", "Schaltbefehl"] };
  assert.deepEqual(choiceValues(fn), ["Alarm", "Schaltbefehl"]);
  assert.deepEqual(choiceValues({ ...fn, value: "Alt" }), ["Alt", "Alarm", "Schaltbefehl"], "a value no longer offered stays visible");
});
