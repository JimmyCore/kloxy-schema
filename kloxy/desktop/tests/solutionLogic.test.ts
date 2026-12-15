// The status bar field of the project (src/project/solutionLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { bothChanged, fieldLabel, fieldTip, fieldWarns, openChoices, projectValue, sameFact, takenMessage, type DeviationRow, type ProjectState } from "../src/project/solutionLogic.ts";

const alone: ProjectState = { open: true, file: null, name: "", error: null, schematics: [], deviations: [], own_points: [], was_in_project: false, taken: 0 };
const dev = (over: Partial<DeviationRow> = {}): DeviationRow => ({ fact: { attribute: "Bauherr" }, label: "Bauherr", schematic: "A", project: "B", received: "B", ...over });

test("the field says whether the schematic has a project and how many values differ", () => {
  assert.equal(fieldLabel(null), "");
  assert.equal(fieldLabel({ ...alone, open: false }), "");
  assert.equal(fieldLabel(alone), "ohne Projekt");
  const inp = { ...alone, file: "C:/p/Halle.kxp", name: "Halle" };
  assert.equal(fieldLabel(inp), "Halle");
  assert.equal(fieldLabel({ ...inp, deviations: [dev()] }), "Halle: 1 Abweichung");
  assert.equal(fieldLabel({ ...inp, deviations: [dev(), dev()] }), "Halle: 2 Abweichungen");
  assert.equal(fieldLabel({ ...alone, error: "kaputt" }), "Projekt nicht lesbar");
});

test("the field warns on deviations, an unreadable project and a lost one", () => {
  assert.equal(fieldWarns(alone), false);
  assert.equal(fieldWarns({ ...alone, was_in_project: true }), true);
  assert.equal(fieldWarns({ ...alone, error: "x" }), true);
  assert.equal(fieldWarns({ ...alone, file: "p.kxp", deviations: [dev()] }), true);
  assert.equal(fieldWarns({ ...alone, file: "p.kxp" }), false);
  assert.match(fieldTip({ ...alone, was_in_project: true }), /nicht gefunden/);
  assert.equal(fieldTip({ ...alone, file: "p.kxp" }), "Projekt p.kxp");
});

test("a deviation tells a missing project value and a change on both sides", () => {
  assert.equal(projectValue(dev({ project: null })), "fehlt im Projekt");
  assert.equal(projectValue(dev()), "B");
  assert.equal(bothChanged(dev()), false);
  assert.equal(bothChanged(dev({ received: "C" })), true);
  assert.equal(bothChanged(dev({ received: null })), false);
  assert.ok(sameFact({ plant_name: "L01" }, { plant_name: "L01" }));
  assert.ok(!sameFact({ plant_name: "L01" }, { plant_function: "L01" }));
});

test("values taken over on opening are reported once with the undo hint", () => {
  assert.equal(takenMessage({ ...alone, file: "p.kxp", taken: 0 }), "");
  assert.equal(takenMessage({ ...alone, file: "p.kxp", taken: 1 }), "1 Projektwert ins Schema übernommen (Rückgängig: Strg+Z).");
  assert.equal(takenMessage({ ...alone, file: "p.kxp", taken: 3 }), "3 Projektwerte ins Schema übernommen (Rückgängig: Strg+Z).");
});

test("own data points that differ from the project count like deviations", () => {
  const own = { key: "H12.PU001.S01", schematic: "Schaltbefehl", project: null };
  const inp: ProjectState = { ...alone, file: "p.kxp", name: "Halle", own_points: [own] };
  assert.equal(fieldLabel(inp), "Halle: 1 Abweichung");
  assert.equal(fieldWarns(inp), true);
  assert.equal(openChoices({ ...inp, deviations: [dev()] }), 2);
  assert.equal(projectValue(own), "fehlt im Projekt");
});
