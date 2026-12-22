import { test } from "node:test";
import assert from "node:assert/strict";
import { selectionPatch, selectionMatches } from "../src/selection.ts";

test("a late inspector result cannot describe a different selection of equal size", () => {
  const a = selectionPatch([5, 22], 7);
  const b = selectionPatch(new Set([5, 21]), 7);
  assert.equal(a.selection, b.selection);
  assert.notEqual(a.selectionKey, b.selectionKey);
  const previous = { page: 7, sel: [22, 5] };
  assert.ok(selectionMatches(previous, a.selectionPage, a.selectionKey));
  assert.ok(!selectionMatches(previous, b.selectionPage, b.selectionKey));
  assert.ok(!selectionMatches(previous, 8, a.selectionKey));
  assert.ok(!selectionMatches(null, 7, a.selectionKey));
  assert.ok(!selectionMatches({ page: 7, sel: [] }, 7, ""));
});
