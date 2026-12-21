import { test } from "node:test";
import assert from "node:assert/strict";
import { copyStandard, folder, member, moveFolder, outline, personalTree, readLayout, resolveMember, setMember, updateFolder, validateLayout } from "../src/symbols/personalLibraries.ts";
import { buildRows, type SymEntry } from "../src/symbols/explorerRows.ts";
import type { SymFound } from "../src/symbols/ipc.ts";

function motor(id: string, lib = "A.ewl"): SymEntry {
  return {
    lib, source: lib, company: false, editable: false, where: lib, own: false,
    sym: { id, name: "Motor " + id, kind: "MGer_M", letter: "M", art: "Gerät", device: true, pins: 3, principle: false, fach: "antriebe",
      meaning: { device_class: "motor", title: "Motoren", role: "main", view: "electrical" }, duplicate_id: false,
      family: "A1", family_title: "Motor", variant: id, shadowed: "" },
  };
}

test("a personal library snapshots all variants and round-trips independent names and selections", () => {
  const [one, two] = [motor("A1"), motor("A2")];
  const root = folder("Werkstatt");
  root.children = copyStandard([{ key: "D:motor", label: "Motoren", depth: 0, children: [], syms: [{ ...one, fam: [one, two] }] }]);
  const motors = root.children[0];
  assert.deepEqual(motors.symbols, [member(one), member(two)]);
  const changed = updateFolder(root, { ...setMember(motors, member(two), false), name: "Lüftung" });
  assert.equal(motors.name, "Motoren");
  assert.equal(motors.symbols.length, 2);
  assert.equal(changed.children[0].symbols.length, 1);
  const other = setMember(folder("Service"), member(one), true);
  assert.equal(setMember(other, member(one), true), other);
  const layout = { active: changed.key, roots: [changed, other] };
  assert.deepEqual(readLayout(JSON.stringify(layout)), layout);
  assert.deepEqual(readLayout(null), { roots: [], active: "" });
});

test("moving nested folders preserves descendants and refuses cycles or duplicate sibling names", () => {
  const root = folder("Firma");
  const [a, b, child] = [folder("Heizung"), folder("Lüftung"), folder("Ventile")];
  a.children.push(child);
  root.children.push(a, b);
  assert.equal(moveFolder(root, a.key, child.key), root);
  const moved = moveFolder(root, a.key, b.key);
  assert.deepEqual(outline(moved).map((r) => [r.item.name, r.depth]), [["Firma", 0], ["Lüftung", 1], ["Heizung", 2], ["Ventile", 3]]);
  const without = moveFolder(moved, a.key, null);
  assert.deepEqual(outline(without).map((r) => r.item.name), ["Firma", "Lüftung"]);
  const duplicate = updateFolder(root, { ...a, name: " lüftung " });
  assert.match(validateLayout({ active: "", roots: [duplicate] }), /Name/);
  assert.throws(() => readLayout('{"roots":[{}]}'));
  assert.throws(() => readLayout(JSON.stringify({ roots: [root, root], active: "" })));
  assert.throws(() => readLayout(JSON.stringify({ roots: [folder(" ")], active: "" })));
});

test("search is scoped to the library, follows folder names and never rebinds a missing source", () => {
  const one = motor("A1");
  const other = motor("A2");
  const index = new Map([[one.sym.id, one], [other.sym.id, other]]);
  const root = folder("Projekt");
  const child = setMember(folder("Heizkreis"), member(one), true);
  root.children = [child, folder("Reserve")];
  const full = personalTree(root, index, null, "", []);
  assert.equal(full.count, 1);
  assert.equal(full.roots[0].children.length, 2, "empty folders remain editable");
  const found = personalTree(root, index, null, "heizkreis", []);
  assert.equal(found.roots[0].children.length, 1);
  assert.equal(found.count, 1);
  const scoped = personalTree(root, index, null, "Zuluft", [{ id: "A2", variants: [] } as SymFound]);
  assert.equal(scoped.count, 0);
  assert.equal(personalTree(root, index, () => false, "", []).count, 0);
  const rows = buildRows(found.roots, index, { favs: [], recent: [], rev: 0 }, new Set(found.keys));
  assert.deepEqual(rows.filter((r) => r.t === "sym").map((r) => r.e.sym.id), ["A1"]);
  index.set("A1", motor("A1", "B.ewl"));
  assert.equal(resolveMember(member(one), index), undefined);
  const missing = personalTree(root, index, null, "", []);
  assert.equal(missing.missing, 1);
  assert.equal(missing.count, 0);
  assert.equal(child.symbols.length, 1);
});
