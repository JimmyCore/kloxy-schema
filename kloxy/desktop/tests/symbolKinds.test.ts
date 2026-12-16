// Kinds and text fields of a symbol (src/symbols/symbolKinds.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { fieldKey, fieldOf, fieldShort, GRAPHIC, kindText, sameField, sameKind, type SymField } from "../src/symbols/symbolKinds.ts";

test("a field survives the round trip through its select value", () => {
  const all: SymField[] = ["tag", "type", "desc", "place", "location", "note", "label", { text: 1 }, { text: 4 }, { other: "sXyz" }];
  for (const f of all) assert.deepEqual(fieldOf(fieldKey(f)), f, fieldKey(f));
  assert.equal(fieldKey({ text: 2 }), "text2");
  assert.equal(fieldKey({ other: "sXyz" }), "other:sXyz");
  assert.ok(sameField({ text: 3 }, { text: 3 }));
  assert.ok(!sameField({ text: 3 }, { text: 4 }));
});

test("short names on the drawing surface", () => {
  assert.equal(fieldShort("tag"), "BMK");
  assert.equal(fieldShort({ text: 1 }), "Text 1");
  assert.equal(fieldShort("location"), "Lage");
  assert.equal(fieldShort({ other: "sXyz" }), "sXyz", "an unknown field shows as read");
});

test("kinds compare by role and family", () => {
  assert.ok(sameKind({ role: "main", family: "Ger_B" }, { role: "main", family: "Ger_B" }));
  assert.ok(!sameKind({ role: "main", family: "Ger_B" }, { role: "part", family: "Ger_B" }));
  assert.ok(sameKind(null, null));
  assert.ok(!sameKind(GRAPHIC, null));
  assert.equal(kindText(GRAPHIC), "Grafik");
  assert.equal(kindText({ role: "linked", family: "Kon_NC" }), "Kon_NC Verweis");
  assert.equal(kindText({ role: "other", family: "Abc_D" }), "Abc_D");
});
