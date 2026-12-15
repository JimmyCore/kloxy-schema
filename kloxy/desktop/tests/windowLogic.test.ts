// Logic of the settings window (src/settings/windowLogic.ts) on the real registry: `src-tauri/testdata/registry.json` is
// the definitions as the core sends them (a Rust test keeps it in step). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import type { Extra, View, Who } from "../src/settings/windowLogic.ts";
import type { SettingDef, SettingKind, SettingScope } from "../src/settings/ipc.ts";

register("./tsResolve.mjs", import.meta.url);
const { areaEntries, canLock, choiceAsSwitches, choiceValue, deviationCount, editable, firstArea, groupRows, listLines, normalize, numberChoices, numberText, offers, openHit, parseJson, parseLines, parseNumber, patternProblem, patternSample, resetValue, resolveTarget, rowsOf, sameValue, scopeNote, searchHits, shown, stepIndex, userPatch, valueSummary } = await import("../src/settings/windowLogic.ts");
const { COVERED } = await import("../src/settings/covered.ts");
const { onTarget, setTarget, takeTarget } = await import("../src/settings/target.ts");

const registry: SettingDef[] = JSON.parse(readFileSync(new URL("../src-tauri/testdata/registry.json", import.meta.url), "utf8"));
const SCOPE_IDS: SettingScope[] = ["user", "company", "project"];
const view = (scope: SettingScope, extra: Partial<View> = {}): View => ({ scope, simple: false, deviations: false, area: null, ...extra });

/** A definition for the cases of origin and deviation, with values of its own. */
const make = (key: string, extra: Partial<SettingDef> = {}): SettingDef => ({
  key,
  area: "drawing",
  area_label: "Zeichnungsstil",
  area_rank: 4,
  section: "Raster und Fang",
  effective: null,
  missing: false,
  level: "basis",
  label: key,
  help: "Hilfe",
  synonyms: [],
  scopes: ["company", "project"],
  lockable: true,
  effect: "new_work",
  touches: null,
  preview: null,
  unit: "",
  kind: { type: "number", min: 1, max: 9, presets: [], automatic: null },
  default: 5,
  value: 5,
  origin: "default",
  locked: false,
  company: null,
  project: null,
  ...extra,
});

test("the registry fixture holds every setting with label, help, area and a control for its kind", () => {
  assert.ok(registry.length > 60, "the registry is not empty");
  const kinds = new Set(["switch", "choice", "number", "text", "pattern", "path", "list", "record"]);
  for (const d of registry) {
    assert.ok(d.label && d.help && d.area && d.area_label && d.section, `${d.key} needs label, help, area and group`);
    assert.ok(kinds.has(d.kind.type), `${d.key}: no control for ${d.kind.type}`);
    assert.ok(d.scopes.length > 0, d.key);
  }
  for (const [covered, block] of Object.entries(COVERED)) {
    assert.ok(registry.some((d) => d.key === covered) && registry.some((d) => d.key === block), `${covered} and ${block} are settings`);
    assert.ok(!COVERED[block], "a block is not covered by another one");
  }
});

test("every setting is found by its label, by every synonym and by its key, at any level", () => {
  for (const d of registry) {
    for (const word of [d.label, ...d.synonyms, d.key]) {
      const hits = searchHits(registry, [], word).map((h) => h.id);
      assert.ok(hits.includes(d.key), `"${word}" does not find ${d.key}`);
    }
  }
  const expert = registry.find((d) => d.level === "experte");
  assert.ok(expert && searchHits(registry, [], expert.label).some((h) => h.id === expert.key), "an expert setting is found");
});

test("search takes umlauts as typed, ranks the label first and wants every word", () => {
  assert.equal(normalize("Schriftgrösse"), normalize("Schriftgroesse"));
  assert.ok(searchHits(registry, [], "Schriftgroesse Logo").some((h) => h.id === "company.logo_size"));
  assert.ok(searchHits(registry, [], "Aderfarbe").some((h) => h.id === "norm.conductor_colours"), "a synonym in German");
  const hits = searchHits(registry, [], "raster");
  assert.equal(hits[0].label.toLowerCase().includes("raster"), true, "a label that has the word comes first");
  assert.deepEqual(searchHits(registry, [], "   "), []);
  assert.deepEqual(searchHits(registry, [], "raster gibtesnicht"), []);
  const extras: Extra[] = [{ id: "extra.keys", area: "program", scope: "user", label: "Tastenkürzel", synonyms: ["Shortcuts"] }];
  const plug = searchHits(registry, extras, "shortcuts");
  assert.deepEqual(plug.map((h) => [h.id, h.extra, h.where]), [["extra.keys", true, "Programm"]]);
});

test("simple mode lists the basic level only, a search and the tree reach every setting in two steps", () => {
  const basic = rowsOf(registry, view("user", { simple: true }));
  assert.ok(basic.length > 0 && basic.every((d) => d.level === "basis" && offers(d, "user")));
  assert.ok(basic.length < rowsOf(registry, view("user")).length, "simple mode hides the rest");
  for (const d of registry) {
    for (const scope of d.scopes) {
      // path 1: the tree. One click on its area (the mode "Alle") lists it
      assert.ok(rowsOf(registry, view(scope, { area: d.area })).includes(d), `${d.key} is not under its area in ${scope}`);
      // path 2: search and one click. The hit opens the scope and the area, and leaves the simple mode for an expert setting
      const hit = searchHits(registry, [], d.label).find((h) => h.id === d.key);
      assert.ok(hit);
      const to = openHit(hit, "user");
      assert.ok(d.scopes.includes(to.scope) && to.area === d.area);
      const simple = to.simple ?? true;
      assert.ok(rowsOf(registry, { scope: to.scope, simple, deviations: false, area: to.area }).includes(d), `${d.key} is not shown after its hit`);
    }
  }
});

test("a hit stays in the scope it is in when the setting has it", () => {
  const both = searchHits(registry, [], "Firmentexte")[0];
  assert.equal(openHit(both, "company").scope, "company");
  assert.equal(openHit({ ...both, scopes: ["company", "project"] }, "project").scope, "project");
  assert.equal(openHit({ ...both, scopes: ["company", "project"] }, "user").scope, "company");
  assert.equal(openHit({ ...both, level: "experte" }, "company").simple, false);
  assert.equal(openHit({ ...both, level: "basis" }, "company").simple, null);
});

test("deep links resolve scope, area and mode from the setting", () => {
  const grid = resolveTarget(registry, { key: "sheet.grid" }, "project");
  assert.deepEqual([grid.scope, grid.area, grid.key], ["user", "drawing", "sheet.grid"]);
  const crosshair = resolveTarget(registry, { key: "sheet.crosshair" }, "user");
  assert.equal(crosshair.simple, false, "an expert setting ends the simple mode");
  assert.equal(resolveTarget(registry, { key: "tags.pattern", scope: "company" }, "user").scope, "project", "a scope the setting does not have is replaced");
  assert.equal(resolveTarget(registry, { key: "norm.required_documents" }, "company").scope, "company");
  assert.deepEqual(resolveTarget(registry, { key: "gibt.es.nicht", scope: "company" }, "user"), { scope: "company", area: null, key: null, simple: null });
  assert.deepEqual(resolveTarget(registry, { area: "program", key: "extra.sheet_design" }, "company"), { scope: "company", area: "program", key: "extra.sheet_design", simple: null }, "a plug-in is named by area and id");
});

test("the tree keeps its areas in the order of the plan and counts what each shows", () => {
  const entries = areaEntries(registry, view("user"));
  const ranks = entries.map((e) => registry.find((d) => d.area === e.id)!.area_rank);
  assert.deepEqual(ranks, [...ranks].sort((a, b) => a - b));
  assert.equal(entries.reduce((n, e) => n + e.count, 0), rowsOf(registry, view("user")).length);
  // the same entries in every scope and mode: only the counts change
  for (const scope of SCOPE_IDS) assert.deepEqual(areaEntries(registry, view(scope, { simple: true, deviations: true })).map((e) => e.id), entries.map((e) => e.id));
  assert.equal(areaEntries(registry, view("project")).find((e) => e.id === "program")!.count, 0);
  assert.equal(firstArea(entries), entries.find((e) => e.count > 0)!.id);
  assert.equal(firstArea([]), null);
});

test("groups get headers only where there is more than one", () => {
  const drawing = groupRows(rowsOf(registry, view("company", { area: "drawing" })), false);
  assert.ok(drawing.length > 1 && drawing.every((g) => g.title === g.defs[0].section));
  const one = groupRows([make("a.b"), make("a.c")], false);
  assert.deepEqual(one.map((g) => g.title), [""]);
  const all = groupRows(rowsOf(registry, view("user")), true);
  assert.ok(all.every((g) => g.title.startsWith(g.defs[0].area_label)));
  assert.deepEqual(all.map((g) => g.defs[0].area_rank), all.map((g) => g.defs[0].area_rank).sort((a, b) => a - b));
});

test("the origin of a value follows the layers: default, user, company, project, lock", () => {
  const user = make("sheet.grid", { scopes: ["user"], lockable: false, default: 5, value: 5 });
  assert.deepEqual([shown(user, "user").origin, shown(user, "user").deviates], ["default", false]);
  const changed = { ...user, value: 8, origin: "user" as const };
  assert.deepEqual([shown(changed, "user").origin, shown(changed, "user").deviates], ["user", true]);
  // company: the layer's own value, else the default
  const none = make("x.a");
  assert.deepEqual([shown(none, "company").value, shown(none, "company").origin, shown(none, "company").deviates], [5, "default", false]);
  const set = { ...none, company: 7, value: 7, origin: "company" as const };
  assert.deepEqual([shown(set, "company").value, shown(set, "company").origin, shown(set, "company").deviates], [7, "company", true]);
  assert.equal(shown({ ...none, company: 5 }, "company").deviates, false, "the default as a company value is no deviation");
  // project: differs from what the company gives
  const project = { ...set, project: 9, value: 9, origin: "project" as const };
  assert.deepEqual([shown(project, "project").value, shown(project, "project").origin, shown(project, "project").inherited, shown(project, "project").deviates], [9, "project", 7, true]);
  assert.equal(shown({ ...project, project: 7, value: 7 }, "project").deviates, false, "the same as the company is no deviation");
  // a lock: the company value wins and the project's own value does not count
  const locked = { ...project, locked: true, value: 7, origin: "company" as const };
  assert.deepEqual([shown(locked, "project").value, shown(locked, "project").origin, shown(locked, "project").locked, shown(locked, "project").deviates], [7, "company", true, false]);
  assert.ok(sameValue({ a: 1, b: [1, 2] }, { b: [1, 2], a: 1 }) && !sameValue([1, 2], [2, 1]));
});

test("the differences view lists what deviates in the scope, across all areas, and counts it", () => {
  const a = make("a.one", { scopes: ["company", "project"], company: 7, value: 7, origin: "company" });
  const b = make("b.two", { area: "numbering", area_label: "Nummerierung", area_rank: 2 });
  const c = make("c.three", { scopes: ["user"], lockable: false, value: 1, origin: "user", default: 5 });
  const defs = [a, b, c];
  assert.deepEqual(rowsOf(defs, view("company", { deviations: true })).map((d) => d.key), ["a.one"]);
  assert.deepEqual(rowsOf(defs, view("user", { deviations: true })).map((d) => d.key), ["c.three"]);
  assert.deepEqual(rowsOf(defs, view("project", { deviations: true })).map((d) => d.key), [], "the project holds nothing of its own");
  assert.equal(deviationCount(defs, "company"), 1);
  assert.equal(deviationCount(defs, "user"), 1);
  assert.deepEqual(areaEntries(defs, view("company", { deviations: true })).map((e) => [e.id, e.count]), [["numbering", 0], ["drawing", 1]]);
});

test("who may change what, and why not", () => {
  const d = make("a.one");
  const manager: Who = { manager: true, project: true };
  const user: Who = { manager: false, project: false };
  assert.equal(editable(d, "user", manager).ok, false, "the setting has no user layer");
  assert.equal(editable(d, "company", manager).ok, true);
  assert.match(editable(d, "company", user).why, /Firmenstandard/);
  assert.equal(editable(d, "project", user).why, "Kein Projekt geöffnet");
  assert.equal(editable({ ...d, locked: true }, "project", manager).why, "Von der Firma festgelegt");
  assert.equal(canLock(d, "company", manager), true);
  assert.equal(canLock(d, "project", manager), false);
  assert.equal(canLock(d, "company", user), false);
  assert.equal(canLock({ ...d, lockable: false }, "company", manager), false);
  assert.equal(scopeNote("company", user) !== "", true);
  assert.equal(scopeNote("project", { manager: true, project: false }), "Kein Projekt geöffnet");
  assert.equal(scopeNote("user", user), "");
});

test("a reset takes the company's and the project's value away and gives the user the default", () => {
  const d = make("sheet.grid", { default: 5, value: 8 });
  assert.equal(resetValue(d, "user"), 5);
  assert.equal(resetValue(d, "company"), null);
  assert.equal(resetValue(d, "project"), null);
  assert.deepEqual(userPatch("sheet.grid", 5), { sheet: { grid: 5 } });
});

test("numbers are read with decimal comma, unit, automatic value and range", () => {
  const k: Extract<SettingKind, { type: "number" }> = { type: "number", min: 0.5, max: 500, presets: [2.5, 10], automatic: { value: 0, label: "Wie das Blatt" } };
  assert.deepEqual(parseNumber("2,5", k, "pt"), { ok: true, value: 2.5 });
  assert.deepEqual(parseNumber("10 pt", k, "pt"), { ok: true, value: 10 });
  assert.deepEqual(parseNumber("", k, "pt"), { ok: true, value: 0 });
  assert.deepEqual(parseNumber("wie das blatt", k, "pt"), { ok: true, value: 0 });
  assert.deepEqual(parseNumber("501", k, "pt"), { ok: false, why: "Zulässig: 0,5 bis 500 pt" });
  assert.equal(parseNumber("abc", k, "pt").ok, false);
  assert.equal(parseNumber("", { ...k, automatic: null }, "pt").ok, false);
  assert.equal(numberText(0, k), "");
  assert.equal(numberText(2.5, k), "2,5");
  assert.deepEqual(numberChoices(k, "pt"), ["Wie das Blatt", "2,5 pt", "10 pt"]);
});

test("choices, patterns, lists and records have what their controls need", () => {
  assert.equal(choiceAsSwitches([{ label: "Klein" }, { label: "Ganz" }, { label: "Aus" }]), true);
  assert.equal(choiceAsSwitches([{ label: "Nächste freie Nummer" }, { label: "Zwischennummer (4.1)" }]), false);
  assert.equal(choiceAsSwitches([1, 2, 3, 4].map((n) => ({ label: `${n}` }))), false);
  assert.equal(choiceValue("2", 1), 2);
  assert.equal(choiceValue("seite", "fliessend"), "seite");
  const placeholders = [
    { token: "{blatt}", label: "Blattnummer", sample: "101" },
    { token: "{bk}", label: "Kennbuchstabe", sample: "M" },
    { token: "{pfad}", label: "Pfad", sample: "2" },
  ];
  assert.equal(patternSample("{blatt}{bk}{pfad}", placeholders), "101M2");
  assert.equal(patternSample("{bk}.{blatt}{pfad}", placeholders), "M.1012");
  assert.equal(patternProblem("{blatt}_{bk}{pfad}", placeholders), "");
  assert.match(patternProblem("{blatt}{xx}", placeholders), /\{xx\}/);
  assert.match(patternProblem("{blatt}{bk", placeholders), /Platzhalter/);
  assert.match(patternProblem("blatt}", placeholders), /Klammer/);
  assert.deepEqual(parseLines(" a \r\n\nb\n"), ["a", "b"]);
  assert.deepEqual(listLines(["a", 3, "b"]), ["a", "b"]);
  assert.deepEqual(listLines(null), []);
  assert.deepEqual([valueSummary([]), valueSummary({ a: 1 }), valueSummary([1, 2, 3]), valueSummary(null)], ["leer", "1 Eintrag", "3 Einträge", "leer"]);
  assert.deepEqual(parseJson('{"a":1}'), { ok: true, value: { a: 1 } });
  assert.equal(parseJson("{").ok, false);
});

test("the pattern of the registry shows a sample for the tag the company knows", () => {
  const pattern = registry.find((d) => d.key === "tags.pattern")!;
  assert.equal(pattern.kind.type, "pattern");
  if (pattern.kind.type === "pattern") assert.equal(patternSample("{blatt}{bk}{pfad}", pattern.kind.placeholders), "101M2");
});

test("arrow keys, Home and End move through a list", () => {
  assert.deepEqual(["ArrowDown", "ArrowUp", "Home", "End", "x"].map((k) => stepIndex(1, k, 4)), [2, 0, 0, 3, null]);
  assert.equal(stepIndex(3, "ArrowDown", 4), 3);
  assert.equal(stepIndex(0, "ArrowUp", 4), 0);
  assert.equal(stepIndex(0, "ArrowDown", 0), null);
});

test("a deep link waits for the window, and an open window hears it", () => {
  assert.equal(takeTarget(), null);
  let heard = 0;
  const off = onTarget(() => (heard += 1));
  setTarget({ key: "tags.pattern" });
  assert.equal(heard, 1);
  assert.deepEqual(takeTarget(), { key: "tags.pattern" });
  assert.equal(takeTarget(), null, "a target is used once");
  off();
  setTarget(null);
  assert.equal(heard, 1);
});
