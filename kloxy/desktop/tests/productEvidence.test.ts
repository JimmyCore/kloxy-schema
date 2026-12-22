import { test } from "node:test";
import assert from "node:assert/strict";
import { checklist, complete, describe, millivolts, type Observation } from "../src/catalog/evidence.ts";

test("field review keeps the source and distinguishes pending additions", () => {
  const y: Observation = {
    variant: { maker: "Test", series: "A", order: "AX", revision: "B", market: "CH" },
    source: "Blatt", page: 3,
    fact: { field: "endpoint", kind: "lead", name: "3", role: "signal_in", function: "Y" },
  };
  const u: Observation = { ...y, fact: { field: "signal", function: "U", code: "2-10V" } };
  const rows = checklist([{ observation: y, reviewer: null }, { observation: u, reviewer: "Eva" }], [y], [{ ...y, page: 4 }]);
  assert.match(rows[0].text, /CH · B · Blatt · S. 3 · Ader · 3 · Y · Eingang/);
  assert.deepEqual(rows.map(r => [r.pending, r.checked, r.reviewer]), [[false, true, null], [false, false, "Eva"], [true, false, undefined]]);
  assert.equal(describe(u.fact), "U · 2-10V");
});

test("supply uses millivolts and never parses a partial value", () => {
  assert.equal(describe({ field: "supply", millivolts: millivolts("19,2"), current: "ac_dc" }), "19.2 V AC/DC");
  assert.equal(millivolts("1.001"), 1001);
  for (const value of ["", "24 V", "0", "-1", "2.5.1", "0,0001", "5000000"]) {
    assert.equal(complete({ field: "supply", millivolts: millivolts(value), current: "ac" }), false);
  }
});
