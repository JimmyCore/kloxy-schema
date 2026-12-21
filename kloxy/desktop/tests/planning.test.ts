import test from "node:test";
import assert from "node:assert/strict";
import { parsePlanning } from "../src/project/planning.ts";

const source = { document: "Pilot", version: "2", author: "A", location: "Sheet" };
test("Excel preserves explicit zero, absence and unknown separately", () => {
  const rows = parsePlanning("P\tLeistung\t0\tBestätigt\r\nK\tKühlung\tNein\tBestätigt\nR;Kühlung;;Offen", source);
  assert.deepEqual(rows.map(r => r.evidence.value), [0, false, null]);
  assert.equal(rows[0].evidence.unit, "kW");
  assert.equal(rows[2].evidence.source.location, "Sheet · 3");
  assert.throws(() => parsePlanning("P;Leistung;2,2\nP;Leistung;unbekannt", source), /Zeile 2 · Leistung/);
});

test("schedule, IFC and exclusions use the reviewed batch commands", () => {
  const rows = parsePlanning("K;Raumtyp;Klasse;24\nR;Raum;101;K\nR;IFC;G101\nR;Kühlung;;Nicht zutreffend;Ausnahme\nK;Versorgung;H;space:2,space:3", source);
  assert.deepEqual(rows.map(r=>r.op), ["add","add","match","set","serve"]);
  assert.equal(rows[0].quantity,24);
  assert.equal(rows[3].status,"excluded");
  assert.deepEqual(rows[4].zones,["space:2","space:3"]);
});
