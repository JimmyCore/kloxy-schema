import test from "node:test";
import assert from "node:assert/strict";
import { decisionOrder, parsePlanning } from "../src/project/planning.ts";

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

test("equipment roles are distinct from room properties and keep original units", () => {
  const rows = parsePlanning("V;Ventilator;Zuluft;L\nK;Klappe;Aussenluft;L\nF;Fühler;Luft;L\nG;Raumgerät;Regler;L\nV;Leistung;1500 W\nV;Leistung;1,5 kW\nR;Sensor;CO2", source);
  assert.deepEqual(rows.slice(0,4).map(r=>r.kind), ["fan","damper","sensor","room_device"]);
  assert.deepEqual(rows.slice(4,6).map(r=>[r.evidence.value,r.evidence.unit]), [[1500,"W"],[1.5,"kW"]]);
  assert.equal(rows[6].key,"sensor");
  assert.throws(()=>parsePlanning("V;Leistung;W",source));
});

test("decisions follow stable object bindings, keep blockers first and defer without dropping a row",()=>{
  const rows=[
    {id:"A",blocker:true,deferred:true,affected:[]},
    {id:"B",blocker:false,deferred:false,affected:[]},
    {id:"C",blocker:true,deferred:false,affected:[]},
    {id:"D",blocker:true,deferred:false,affected:["pump"]},
  ];
  const items={pump:{binding:"aggregate:42"}};
  const ordered=decisionOrder(rows,"aggregate:42",items);
  assert.deepEqual(ordered.map(q=>q.id),["D","C","B","A"]);
  assert.equal(rows[0].id,"A");
  assert.deepEqual(decisionOrder(rows,"aggregate:43",items).map(q=>q.id),["C","D","B","A"]);
});
