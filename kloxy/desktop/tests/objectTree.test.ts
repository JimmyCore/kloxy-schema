// Objects and links of the project tree (src/project/objectTree.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import type { LinkRow, ProjectTreeOut } from "../src/project/objectTree.ts";

register("./tsResolve.mjs", import.meta.url);
const { filterTree, linkRows, plainLabel } = await import("../src/project/objectTree.ts");

const row = (kind: string, kind_label: string, n: number, name: string): LinkRow => ({ id: `${kind}:${n}`, kind, kind_label, label: `${kind_label} «${name}»` });

test("the label without the kind word", () => {
  assert.equal(plainLabel(row("plant", "Anlage", 1, "=L01 Lüftung")), "=L01 Lüftung");
  assert.equal(plainLabel({ id: "x:1", kind: "x", kind_label: "X", label: "ohne Klammern" }), "ohne Klammern");
});

test("links come as arrows: what the object refers to first, then what refers to it", () => {
  const rows = linkRows({ to: [row("party", "Beteiligter", 1, "Bauherr Muster"), row("plant", "Anlage", 1, "=L01")], from: [row("offer", "Offerte", 2, "2026-002"), row("offer", "Offerte", 1, "2026-001")] });
  assert.deepEqual(
    rows.map((r) => `${r.arrow} ${r.link.id}`),
    ["→ plant:1", "→ party:1", "← offer:1", "← offer:2"],
  );
});

test("the filter keeps the objects that contain the text and drops empty kinds", () => {
  const t: ProjectTreeOut = { has_project: true, groups: [{ kind: "plant", label: "Anlage", items: [row("plant", "Anlage", 1, "=L01 Lüftung"), row("plant", "Anlage", 2, "=H01 Heizung")] }, { kind: "offer", label: "Offerte", items: [row("offer", "Offerte", 1, "2026-001")] }] };
  assert.equal(filterTree(t, "").length, 2);
  const f = filterTree(t, "heiz");
  assert.deepEqual(f.map((g) => g.items.map((i) => i.id)), [["plant:2"]]);
  assert.equal(filterTree(t, "gibtsnicht").length, 0);
});
