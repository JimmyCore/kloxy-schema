// The building structure in the window «Gebäude und Anlagen» (src/project/buildings.ts). Run: `node --test
// "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import type { SpaceKind, SpaceRow } from "../src/project/buildings.ts";

register("./tsResolve.mjs", import.meta.url);
const { childKind, devicesOf, emptyAddress, mayLieIn, pairsOf, parentChoices, partyFor, plantOut, plantProblem, SPACE_KINDS, spaceProblem, tree, withParty } = await import("../src/project/buildings.ts");

const row = (id: string, kind: SpaceKind, parent: string | null, code: string): SpaceRow => ({ id, kind, kind_label: "", parent, code, name: "", usage: "", address: emptyAddress(), register_id: "", from_ifc: false, location: "" });

const spaces = [row("r2", "room", "eg", "E.10"), row("r1", "room", "eg", "E.2"), row("eg", "floor", "b", "EG"), row("ug", "floor", "b", "UG"), row("z", "zone", "b", "Z1"), row("b", "building", null, "MZH")];

test("the kinds and what lies in what follow the project model", () => {
  const rust = readFileSync(new URL("../../crates/kxproject/src/structure.rs", import.meta.url), "utf8");
  for (const [code, label] of SPACE_KINDS) assert.ok(rust.includes(`= "${code}", "${label}"`), code);
  assert.ok(mayLieIn("site", null) && mayLieIn("building", null) && mayLieIn("building", "site"));
  assert.ok(mayLieIn("room", "floor") && !mayLieIn("room", "building") && !mayLieIn("zone", "zone"));
  assert.equal(childKind("building"), "floor");
});

test("the tree puts each part after its parent, floors before zones, numbers in their order", () => {
  assert.deepEqual(
    tree(spaces).map((t) => `${"  ".repeat(t.depth)}${t.row.code}`),
    ["MZH", "  EG", "    E.2", "    E.10", "  UG", "  Z1"],
  );
});

test("a part cannot be moved into itself or what lies in it", () => {
  assert.deepEqual(parentChoices(spaces, "floor", "eg").map((s) => s.id), ["b"]);
  assert.deepEqual(parentChoices(spaces, "room", "r1").map((s) => s.id), ["eg", "ug"]);
  assert.deepEqual(parentChoices(spaces, "zone", "b").map((s) => s.id), []);
});

test("saving a part or a plant names what is missing", () => {
  const base = { kind: "room" as SpaceKind, parent: "eg", code: "E.3", name: "", usage: "", address: emptyAddress(), register_id: "" };
  assert.equal(spaceProblem(base, spaces, null), "");
  assert.match(spaceProblem({ ...base, code: "E.2" }, spaces, null), /gibt es dort schon/);
  assert.equal(spaceProblem({ ...base, code: "E.2" }, spaces, "r1"), "");
  assert.match(spaceProblem({ ...base, parent: "b" }, spaces, null), /nicht in «MZH»/);
  assert.match(spaceProblem({ ...base, code: "" }, spaces, null), /Code oder Name/);
  const plant = { code: "=H12", name: "", function: "", trade: null, progress: "planned" as const, serves: [], scopes: [], pairs: [] };
  assert.equal(plantProblem(plant, [], null), "");
  assert.match(plantProblem({ ...plant, code: "=" }, [], null), /braucht einen Code/);
  assert.match(plantProblem(plant, [{ id: "p", code: "H12", name: "", function: "", trade: null, progress: "planned", status: "", serves: [], scopes: [], devices: [], device_tags: [] }], null), /gibt es schon/);
});

test("a plant gives each part of the work to one party, a device can differ", () => {
  const kinds = ["planning", "supply", "mounting", "wiring", "commissioning"] as const;
  let scopes = withParty([], "wiring", "party:1", [...kinds]);
  scopes = withParty(scopes, "supply", "party:2", [...kinds]);
  assert.deepEqual(scopes.map((s) => s.scope), ["supply", "wiring"]);
  assert.equal(partyFor(scopes, "supply"), "party:2");
  assert.deepEqual(withParty(scopes, "supply", "", [...kinds]).map((s) => s.scope), ["wiring"]);

  const devices = [{ tag: "Y1", scopes: [{ scope: "supply" as const, party: "party:3" }, { scope: "commissioning" as const, party: "party:1" }] }];
  const pairs = pairsOf(devices);
  assert.equal(pairs.length, 2);
  assert.deepEqual(devicesOf([...pairs, { tag: "-M1", scope: "wiring", party: "party:2" }]), [...devices, { tag: "M1", scopes: [{ scope: "wiring", party: "party:2" }] }]);

  const plant = { code: "H12", name: "", function: "", trade: null, progress: "planned" as const, serves: [], scopes, pairs };
  assert.equal(plantProblem(plant, [], null), "");
  assert.deepEqual(plantOut(plant).devices, devices);
  assert.match(plantProblem({ ...plant, pairs: [...pairs, { tag: "-Y1", scope: "supply", party: "party:1" }] }, [], null), /zweimal/);
  assert.match(plantProblem({ ...plant, pairs: [{ tag: " ", scope: "supply", party: "party:1" }] }, [], null), /Kennzeichen/);
  assert.match(plantProblem({ ...plant, pairs: [{ tag: "Y2", scope: "supply", party: "" }] }, [], null), /Beteiligten/);
});
