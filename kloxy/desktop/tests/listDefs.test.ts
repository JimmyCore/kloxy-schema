// List definitions in the list editor (src/lists/listDefs.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import type { ListDef, Value } from "../src/lists/listDefs.ts";

register("./tsResolve.mjs", import.meta.url);
const { condOp, condValues, copyAs, makeCond, menuLists, move, newId, parseTable, pickerFields, saveProblem, tableText, toKind, VALUE_KINDS, valueKind, valuePaths, withPath } = await import("../src/lists/listDefs.ts");

const presets: ListDef[] = JSON.parse(readFileSync(new URL("../../crates/kxdocs/src/lists/presets.json", import.meta.url), "utf8"));

test("every value of the presets has a kind the editor knows", () => {
  const kinds = new Set<string>(VALUE_KINDS.map((k) => k.kind));
  for (const p of presets) for (const c of p.columns) assert.ok(kinds.has(valueKind(c.value)), `${p.id}: ${JSON.stringify(c.value)}`);
});

test("changing the kind of a value keeps its field", () => {
  const v: Value = { join: "tag" };
  assert.deepEqual(toKind(v, "field"), { field: "tag" });
  assert.deepEqual(toKind(v, "count_if"), { count_if: { path: "tag", in: [] } });
  assert.deepEqual(toKind(v, "first"), { first: ["tag"] });
  assert.equal(toKind(v, "count"), "count");
  assert.deepEqual(toKind("count", "field"), { field: "" });
  const iff = toKind(v, "if");
  assert.deepEqual(valuePaths(iff), ["tag", "tag"]);
  assert.deepEqual(withPath({ lookup: { path: "a", table: { x: "y" } } }, "b"), { lookup: { path: "b", table: { x: "y" } } });
});

test("conditions and lookup tables go to text and back", () => {
  const c = makeCond("channel", "in", "DI, DO,, ");
  assert.deepEqual(c, { path: "channel", in: ["DI", "DO"] });
  assert.equal(condOp(c), "in");
  assert.equal(condValues(c), "DI, DO");
  assert.equal(condOp(makeCond("tag", "unset", "")), "unset");
  const t = { BK: "schwarz", BU: "blau" };
  assert.deepEqual(parseTable(tableText(t)), t);
  assert.deepEqual(parseTable("ohne Gleich\n = leer\nGNYE = grün-gelb"), { GNYE: "grün-gelb" });
});

test("a new list gets a free id from its title, as the core makes it", () => {
  assert.equal(newId("Kabel mit Aderfarben!", []), "kabel_mit_aderfarben");
  assert.equal(newId("Geräte", ["geraete"]), "geraete_2");
  assert.equal(newId("–", []), "liste");
  const copy = copyAs(presets[0], "Meine Stückliste", [presets[0].id]);
  assert.equal(copy.id, "meine_stueckliste");
  assert.notEqual(copy.columns, presets[0].columns, "a copy, not the same columns");
});

test("saving needs a title, an id, columns with titles and fields", () => {
  const ok: ListDef = { id: "x", title: "X", subject: "device", columns: [{ header: "A", value: { field: "tag" } }] };
  assert.equal(saveProblem(ok), "");
  assert.match(saveProblem({ ...ok, title: " " }), /Titel/);
  assert.match(saveProblem({ ...ok, id: "Mit Leer" }), /Kennung/);
  assert.match(saveProblem({ ...ok, columns: [] }), /Spalte/);
  assert.match(saveProblem({ ...ok, columns: [{ header: "", value: "count" }] }), /Spalte 1/);
  assert.match(saveProblem({ ...ok, columns: [{ header: "A", value: { field: "" } }] }), /kein Feld/);
  for (const p of presets) assert.equal(saveProblem(p), "", p.id);
});

test("columns move within the list", () => {
  assert.deepEqual(move([1, 2, 3], 0, 1), [2, 1, 3]);
  assert.deepEqual(move([1, 2, 3], 0, -1), [1, 2, 3]);
  assert.deepEqual(move([1, 2, 3], 2, -2), [3, 1, 2]);
});

test("the field picker puts what the project fills first", () => {
  const fields = [
    { path: "a", label: "A" },
    { path: "b", label: "B" },
    { path: "c", label: "C" },
  ];
  assert.deepEqual(
    pickerFields(fields, new Map([["c", 5], ["b", 9]])).map((f) => f.path),
    ["b", "c", "a"],
  );
});

test("the menu lists every list the project sees", () => {
  const e = (id: string, title: string, origin: "shipped" | "company") => ({ def: { id, title, subject: "device", columns: [] }, origin, replaces: null, problems: [] });
  assert.deepEqual(menuLists([e("geraete", "Geräte", "shipped"), e("mine", "Meine", "company")]), [
    { id: "geraete", title: "Geräte" },
    { id: "mine", title: "Meine" },
  ]);
});
