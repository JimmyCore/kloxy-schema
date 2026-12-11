// The address book in the window (src/project/addressBook.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { companyLine, edited, emptyCompany, findCompanies, ROLES, saveProblem, type AddressBook } from "../src/project/addressBook.ts";

const book: AddressBook = {
  companies: [
    { ...emptyCompany(), key: "F0002", company: { ...emptyCompany().company, name: "Planer GmbH", address: { ...emptyCompany().company.address, place: "Zürich" } } },
    { ...emptyCompany(), key: "F0001", company: { ...emptyCompany().company, name: "Elektro Muster AG", address: { ...emptyCompany().company.address, place: "Bern" } }, people: [{ key: "P0001", name: "Anna Muster", function: "", email: "", phone: "" }] },
  ],
};

test("search finds by name, place and people, sorted by name", () => {
  assert.deepEqual(findCompanies(book, "").map((c) => c.key), ["F0001", "F0002"]);
  assert.deepEqual(findCompanies(book, "zür").map((c) => c.key), ["F0002"]);
  assert.deepEqual(findCompanies(book, "anna bern").map((c) => c.key), ["F0001"]);
  assert.equal(companyLine(book.companies[1]), "Elektro Muster AG, Bern");
});

test("a company in the form knows whether it changed and whether it can be saved", () => {
  const c = structuredClone(book.companies[1]);
  assert.ok(!edited(book, c));
  c.company.phone = "031";
  assert.ok(edited(book, c));
  assert.match(saveProblem({ ...c, company: { ...c.company, name: " " } }), /Namen/);
  assert.match(saveProblem({ ...c, people: [{ key: "", name: "", function: "", email: "", phone: "" }] }), /Person/);
  assert.equal(saveProblem(c), "");
});

test("the roles are the ones of the project model", () => {
  const rust = readFileSync(new URL("../../crates/kxproject/src/parties.rs", import.meta.url), "utf8");
  const block = rust.slice(rust.indexOf("PartyRole {"), rust.indexOf("}", rust.indexOf("PartyRole {")));
  const codes = [...block.matchAll(/= "([^"]+)", "([^"]+)";/g)].map((m) => [m[1], m[2]]);
  assert.deepEqual(ROLES, codes);
});
