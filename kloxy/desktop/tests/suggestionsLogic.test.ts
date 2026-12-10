// Suggestions in the composer (src/ai/chat/suggestionsLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { SLASH, suggestionsFor } from "../src/ai/chat/suggestionsLogic.ts";

const pages = [
  { num: 1, title: "Deckblatt" },
  { num: 12, title: "Antrieb Pumpe" },
  { num: 13, title: "Lüftung" },
];

test("no suggestion without a trigger word", () => {
  assert.equal(suggestionsFor("Hallo", 5, pages), null);
  assert.equal(suggestionsFor("", 0, pages), null);
});

test("a slash at the start lists all commands, then narrows down", () => {
  const all = suggestionsFor("/", 1, pages);
  assert.equal(all?.from, 0);
  assert.equal(all?.items.length, SLASH.length);
  const some = suggestionsFor("/pl", 3, pages);
  assert.deepEqual(some?.items.map((i) => i.insert), ["/planen"]);
  assert.equal(suggestionsFor("/xyz", 4, pages), null);
});

test("a slash inside a sentence is no command", () => {
  assert.equal(suggestionsFor("bitte /neu", 10, pages), null);
});

test("@ lists the sheets by number prefix or title, at most 8", () => {
  const r = suggestionsFor("zeichne auf @1", 14, pages);
  assert.equal(r?.from, 12);
  assert.deepEqual(r?.items.map((i) => i.insert), ["Blatt 1 ", "Blatt 12 ", "Blatt 13 "]);
  const byTitle = suggestionsFor("@pumpe", 6, pages);
  assert.deepEqual(byTitle?.items.map((i) => i.key), ["p12"]);
  const many = Array.from({ length: 20 }, (_, i) => ({ num: i + 1, title: "x" }));
  assert.equal(suggestionsFor("@", 1, many)?.items.length, 8);
  assert.equal(suggestionsFor("@zzz", 4, pages), null);
});

test("only the text before the caret counts", () => {
  const r = suggestionsFor("/neu später", 4, pages);
  assert.deepEqual(r?.items.map((i) => i.key), ["/neu"]);
});
