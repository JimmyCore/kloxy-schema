// Staged changes of the settings window (src/settings/staging.ts): what waits for "Übernehmen", what a row shows meanwhile,
// resets of a row and of a page, and the order of writing. Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import type { SettingDef } from "../src/settings/ipc.ts";
import type { Who } from "../src/settings/windowLogic.ts";

register("./tsResolve.mjs", import.meta.url);
const S = await import("../src/settings/staging.ts");

const registry: SettingDef[] = JSON.parse(readFileSync(new URL("../src-tauri/testdata/registry.json", import.meta.url), "utf8"));
const def = (key: string): SettingDef => registry.find((d) => d.key === key)!;
const manager: Who = { manager: true, project: true };

const firm = (key: string, extra: Partial<SettingDef> = {}): SettingDef => ({ ...def("revisions.width"), key, default: 2, value: 2, origin: "default", company: null, followed: undefined, project: null, locked: false, ...extra });

test("a staged value shows in its row and marks it; staging the written value again takes it away", () => {
  const grid = { ...def("sheet.grid"), value: 0, default: 0 };
  let staged = S.stage(new Map(), grid, "user", 10);
  assert.equal(S.isStaged(staged, "user", "sheet.grid"), true);
  assert.equal(S.shownStaged(grid, "user", staged).value, 10);
  assert.equal(S.shownStaged(grid, "user", staged).deviates, true);
  staged = S.stage(staged, grid, "user", 0);
  assert.equal(staged.size, 0, "back to what is written: nothing to write");
});

test("company and project: a value of the layer, or null to take it away and follow the level above", () => {
  const d = firm("x.a", { company: 3, value: 3, origin: "company" });
  const staged = S.stage(new Map(), d, "project", 4);
  const s = S.shownStaged(d, "project", staged);
  assert.deepEqual([s.value, s.inherited, s.deviates], [4, 3, true]);
  // a project value taken away shows the company value again
  const own = { ...d, project: 4, value: 4, origin: "project" as const };
  const back = S.stageReset(new Map(), own, "project");
  assert.deepEqual([back.get("project|x.a"), S.shownStaged(own, "project", back).value, S.shownStaged(own, "project", back).deviates], [null, 3, false]);
  // the company layer: its value against the program's default
  const c = S.stage(new Map(), d, "company", 5);
  assert.deepEqual([S.shownStaged(d, "company", c).value, S.shownStaged(d, "company", c).deviates], [5, true]);
  assert.equal(S.stageReset(new Map(), d, "company").get("company|x.a"), null);
  // a locked value stays the company's in the project
  const locked = { ...d, locked: true };
  assert.equal(S.shownStaged(locked, "project", S.stage(new Map(), locked, "project", 9)).value, 3);
});

test("the reset of a page stages every row that deviates and may be changed, nothing else", () => {
  const a = firm("x.a", { company: 3 });
  const b = firm("x.b");
  const c = firm("x.c", { company: 7, lockable: true });
  const rows = S.resettable([a, b, c], "company", new Map(), manager);
  assert.deepEqual(rows.map((d) => d.key), ["x.a", "x.c"]);
  assert.deepEqual(S.resettable([a, b, c], "company", new Map(), { manager: false, project: true }), [], "nothing for a person who cannot change the company");
  const staged = S.stageResetAll(new Map(), rows, "company");
  assert.deepEqual([...staged.entries()], [["company|x.a", null], ["company|x.c", null]]);
  assert.deepEqual(S.resettable([a, b, c], "company", staged, manager), [], "after the staged reset nothing deviates");
});

test("staged changes are written in tree order: Programm, Firmenstandard, Projekt, then page and registry order", () => {
  const grid = def("sheet.grid");
  const rev = def("revisions.scheme");
  const tags = def("tags.rule");
  const theme = def("ui.theme_mode");
  let staged = S.stage(new Map(), tags, "project", "pfad");
  staged = S.stage(staged, rev, "project", "numbers");
  staged = S.stage(staged, rev, "company", "numbers");
  staged = S.stage(staged, grid, "user", 12.5);
  staged = S.stage(staged, theme, "user", 1);
  const order = S.pendingInOrder(registry, staged).map((p) => `${p.scope}:${p.def.key}`);
  assert.deepEqual(order, ["user:ui.theme_mode", "user:sheet.grid", "company:revisions.scheme", "project:tags.rule", "project:revisions.scheme"]);
  const rest = S.done(staged, { scope: "user", def: theme });
  assert.equal(rest.size, 4);
  assert.equal(S.pageStaged(rest, registry, { scope: "project", area: "tagging" }), true);
  assert.equal(S.pageStaged(rest, registry, { scope: "company", area: "tagging" }), false);
});
