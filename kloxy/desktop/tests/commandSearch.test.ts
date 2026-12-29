import assert from "node:assert/strict";
import { test } from "node:test";
import { searchCommands, searchLabel } from "../src/shell/commandSearchLogic.ts";

const run = () => {};
const commands = [
  { id: "edit.find", cmd: "SUCHEN", label: "Suchen", desc: "Texte auf allen Blättern suchen", run },
  { id: "file.open", cmd: "ÖFFNEN", label: "Öffnen", keys: "Strg+O", run },
  { id: "ai.overview", cmd: "KIÜBERSICHT", label: "Übersicht", run },
  { id: "tool.line", cmd: "LEITUNG", label: "Leitung", alias: "L", run },
  { id: "file.save", cmd: "SPEICHERN", label: "Speichern", stage: "pending", run },
  { id: "file.pdf", cmd: "PDF", label: "PDF" },
];
const ids = (q: string) => searchCommands(commands, q).map(c => c.id);

test("quick access follows its defined order and omits unbound actions", () => {
  assert.deepEqual(ids("  "), ["file.open", "edit.find"]);
  assert.deepEqual(ids("speichern"), []);
  assert.deepEqual(ids("PDF"), []);
});

test("search supports German keyboard alternatives, words, shortcuts and aliases", () => {
  for (const q of [" öffnen ", "OEFFNEN", "o\u0308ffnen", "Strg+O", "oeffnen schema"]) {
    assert.equal(ids(q)[0], "file.open");
  }
  assert.equal(ids("L")[0], "tool.line");
  assert.deepEqual(ids("blaettern texte"), ["edit.find"]);
  assert.deepEqual(ids("texte unbekannt"), []);
});

test("the visible label and the original command are both searchable", () => {
  assert.equal(searchLabel(commands[2]), "Chatverlauf");
  assert.deepEqual(ids("Chatverlauf"), ["ai.overview"]);
  assert.deepEqual(ids("KIUEBERSICHT"), ["ai.overview"]);
  assert.equal(searchLabel(commands[3]), "Leitung");
});
