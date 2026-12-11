// Offers in the window «Offerten» (src/project/offers.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import type { OfferView } from "../src/project/offers.ts";

register("./tsResolve.mjs", import.meta.url);
const { countLabel, emptyPosition, money, offerIn, offerProblem, parseMoney, parsePercent, parseQuantity, percent } = await import("../src/project/offers.ts");

test("amounts and rates read and print the Swiss way", () => {
  assert.equal(money(123456789), "1'234'567.89");
  assert.equal(money(-5), "-0.05");
  assert.equal(money(8500), "85.00");
  assert.equal(parseMoney("1'234.50"), 123450);
  assert.equal(parseMoney("85.-"), 8500);
  assert.equal(parseMoney("CHF 12,5"), 1250);
  assert.equal(parseMoney("zwölf"), null);
  assert.equal(percent(810), "8.1");
  assert.equal(parsePercent("8,1 %"), 810);
  assert.equal(parsePercent("-1"), null);
  assert.equal(parseQuantity("2,5"), 2.5);
  assert.equal(parseQuantity("x"), null);
});

test("a counted quantity names what it counts", () => {
  const p = { ...emptyPosition(), counted: true, what: "devices" as const, count_plant: "plant:1", count_article: "LR24A" };
  assert.equal(countLabel(p, [["devices", "Geräte"]], [["plant:1", "=L01 Lüftung"]]), "Geräte, =L01 Lüftung, Artikel LR24A");
});

test("a draft needs a number, a customer and a text per position", () => {
  const o = { number: "2026-001", date: "", valid_until: "", customer: "party:1", discount: 0, vat: 810, positions: [{ ...emptyPosition(), text: "Stellantrieb" }] };
  assert.equal(offerProblem(o), "");
  assert.match(offerProblem({ ...o, customer: null }), /Kunde/);
  assert.match(offerProblem({ ...o, positions: [emptyPosition()] }), /Position 1/);
  assert.match(offerProblem({ ...o, positions: [{ ...emptyPosition(), text: "x", from_article: true }] }), /Artikel/);
});

test("a view goes back as the head and positions without the computed values", () => {
  const v: OfferView = {
    id: "offer:1", number: "2026-001", version: 1, date: "", valid_until: "", customer: "party:1", discount: 0, vat: 810, status: "draft", status_label: "Entwurf", editable: true,
    positions: [{ ...emptyPosition(), text: "x", quantity_used: 3, price_used: 100, amount: 300, follows: true }],
    totals: { net: 300, discount: 0, vat: 24, gross: 325 }, diffs: [], diff_total: 0, notes: [], order: null,
  };
  assert.deepEqual(offerIn(v).positions, [{ ...emptyPosition(), text: "x" }]);
});
