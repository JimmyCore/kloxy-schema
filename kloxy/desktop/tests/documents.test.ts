// Documents and issue in the window «Dokumente» (src/project/documents.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import type { DocumentRow, DocumentsOut } from "../src/project/documents.ts";

register("./tsResolve.mjs", import.meta.url);
const { heldBy, holders, issueProblem, outdatedFor } = await import("../src/project/documents.ts");

const doc = (number: string, revision: string, release: DocumentRow["release"], issued: DocumentRow["issued"] = []): DocumentRow => ({
  id: `document:${number}`,
  number,
  title: `Blatt ${number}`,
  kind: "sheet",
  dcc: "",
  plant: "=L01",
  revision,
  release,
  release_label: release,
  issued,
});
const to = (party: string, revision: string, outdated: boolean) => ({ party, revision, date: "11.12.2026", purpose: "Zur Ausführung", outdated });

test("a cell shows the revision a party holds and says when it is old", () => {
  const d = doc("101", "C", "released", [to("Bauherr: Muster AG", "B", true), to("Installateur: Elektro AG", "C", false)]);
  assert.equal(heldBy(d, "Bauherr: Muster AG"), "B (alt, jetzt C)");
  assert.equal(heldBy(d, "Installateur: Elektro AG"), "C");
  assert.equal(heldBy(d, "Architekt: X"), "–");
  assert.equal(heldBy(doc("102", "", "draft", [to("Bauherr: Muster AG", "", false)]), "Bauherr: Muster AG"), "o. Rev.");
});

test("the columns are the parties that hold something, in the order of the parties", () => {
  const data = {
    has_project: true,
    documents: [doc("101", "C", "released", [to("Installateur: Elektro AG", "C", false)]), doc("102", "A", "released", [to("Bauherr: Muster AG", "A", false)])],
    issues: [],
    parties: [["party:1", "Bauherr: Muster AG"], ["party:2", "Architekt: X"], ["party:3", "Installateur: Elektro AG"]],
    kinds: [],
    releases: [],
    purposes: [],
  } as unknown as DocumentsOut;
  assert.deepEqual(holders(data), ["Bauherr: Muster AG", "Installateur: Elektro AG"]);
  assert.equal(outdatedFor(data, "Bauherr: Muster AG"), 0);
});

test("what is not released goes only for approval or information", () => {
  const draft = doc("101", "A", "draft");
  const done = doc("102", "A", "released");
  assert.equal(issueProblem([], "execution"), "Keine Dokumente gewählt.");
  assert.equal(issueProblem([draft, done], "approval"), "");
  assert.equal(issueProblem([draft], "information"), "");
  assert.equal(issueProblem([draft, done], "execution"), "101 ist nicht freigegeben.");
  assert.equal(issueProblem([draft, doc("103", "A", "checked")], "as-built"), "101, 103 sind nicht freigegeben.");
  assert.equal(issueProblem([done], "execution"), "");
});
