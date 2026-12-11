// The attributes of the company in the window «Merkmale» (src/project/attributes.ts). Run: `node --test
// "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import type { AttributeRow, ValueType } from "../src/project/attributes.ts";

register("./tsResolve.mjs", import.meta.url);
const { choicesText, defProblem, emptyDef, grouped, keyFrom, parseChoices, typeKind, valueOptions, withKind } = await import("../src/project/attributes.ts");

const row = (applies_to: string, key: string, of_label: string): AttributeRow => ({ def: { ...emptyDef(applies_to), key, label: key }, type_label: "Text", of_label, used: 0 });
const rows = [row("project", "contract", "Projekt"), row("plant", "warranty_until", "Anlage"), row("plant", "service", "Anlage")];

test("a key comes from the label", () => {
  assert.equal(keyFrom("Garantie bis"), "garantie_bis");
  assert.equal(keyFrom("Prüfung fällig (Jahr)"), "pruefung_faellig_jahr");
  assert.equal(keyFrom("1. Inbetriebnahme"), "m_1_inbetriebnahme");
  assert.equal(keyFrom("  "), "");
});

test("the kind of a type keeps unit and choices where they fit", () => {
  const n: ValueType = { number: { unit: "kW" } };
  assert.equal(typeKind(n), "number");
  assert.deepEqual(withKind("number", n), n);
  assert.deepEqual(withKind("choice", n), { choice: [] });
  assert.equal(withKind("date", n), "date");
  assert.deepEqual(withKind("ref", "text"), { ref: "plant" });
  assert.deepEqual(parseChoices(" Gold\n\nSilber \r\n"), ["Gold", "Silber"]);
  assert.equal(choicesText({ choice: ["Gold", "Silber"] }), "Gold\nSilber");
  assert.deepEqual(valueOptions("bool"), ["ja", "nein"]);
  assert.equal(valueOptions("date"), null);
});

test("saving an attribute names what is missing or taken", () => {
  const d = { ...emptyDef("plant"), key: "warranty_until", label: "Garantie bis" };
  assert.match(defProblem(d, rows, null), /gibt es schon/);
  assert.equal(defProblem(d, rows, { of: "plant", key: "warranty_until" }), "");
  assert.equal(defProblem({ ...d, applies_to: "cabinet" }, rows, null), "");
  assert.match(defProblem({ ...d, key: "Garantie" }, rows, null), /Schlüssel/);
  assert.match(defProblem({ ...d, label: " " }, rows, null), /Bezeichnung/);
  assert.match(defProblem({ ...d, key: "kind", value_type: { choice: [] } }, rows, null), /Auswahl/);
});

test("the attributes are grouped by what they are set on", () => {
  assert.deepEqual(
    grouped(rows).map(([l, r]) => [l, r.length]),
    [
      ["Projekt", 1],
      ["Anlage", 2],
    ],
  );
});
