// Logic of the settings window (src/settings/windowLogic.ts) on the real registry: `src-tauri/testdata/registry.json` is
// the definitions as the core sends them (a Rust test keeps it in step). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import type { Extra, Who } from "../src/settings/windowLogic.ts";
import type { SettingDef, SettingKind, SettingScope } from "../src/settings/ipc.ts";

register("./tsResolve.mjs", import.meta.url);
const { canLock, choiceValue, editable, firstPage, listLines, marks, normalize, numberChoices, numberText, pageDefs, pageId, pageLayout, parseJson, parseLines, parseNumber, patternProblem, patternSample, readOnlyNote, resetValue, resolveTarget, sameValue, searchHits, shown, splitGroup, stepIndex, treeOf, usefulHelp, userPatch, valueSummary, valueText } = await import("../src/settings/windowLogic.ts");
const { COVERED } = await import("../src/settings/covered.ts");
const { onTarget, setTarget, takeTarget } = await import("../src/settings/target.ts");

const registry: SettingDef[] = JSON.parse(readFileSync(new URL("../src-tauri/testdata/registry.json", import.meta.url), "utf8"));
const keys: Extra = { id: "extra.keys", area: "keys", scope: "user", label: "Tastenkürzel", synonyms: ["Shortcuts"], section: "", page: { label: "Tastenkürzel", rank: 12 } };

/** A definition for the cases of origin and deviation, with values of its own. */
const make = (key: string, extra: Partial<SettingDef> = {}): SettingDef => ({
  key,
  area: "drawing",
  area_label: "Zeichnen",
  area_rank: 7,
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

test("the registry fixture holds every setting with label, help, page and a control for its kind", () => {
  assert.ok(registry.length > 60, "the registry is not empty");
  const kinds = new Set(["switch", "choice", "number", "text", "pattern", "path", "list", "record"]);
  for (const d of registry) {
    assert.ok(d.label && d.help && d.area && d.area_label && typeof d.section === "string", `${d.key} needs label, help and page`);
    assert.doesNotMatch(`${d.label} ${d.help}`, /AutoCAD|EPLAN|MacSchema|wie bei|wie in /i, `${d.key} says what it does, not what it is like`);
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
  const plug = searchHits(registry, [keys], "shortcuts");
  assert.deepEqual(plug.map((h) => [h.id, h.extra, h.where]), [["extra.keys", true, "Tastenkürzel"]]);
});

test("every setting is on the page of its area under the root of each of its scopes, and its search hit keeps it there", () => {
  const tree = treeOf(registry, []);
  assert.deepEqual(tree.map((r) => r.label), ["Programm", "Firmenstandard", "Projekt"]);
  for (const d of registry) {
    for (const scope of d.scopes) {
      const root = tree.find((r) => r.scope === scope)!;
      assert.ok(root.pages.some((p) => p.area === d.area), `${d.key} has no page under ${root.label}`);
      const layout = pageLayout(registry, [], { scope, area: d.area, label: d.area_label });
      const keysOn = layout.flatMap((g) => g.items).map((i) => (i.kind === "def" ? i.def.key : i.extra.id));
      assert.ok(keysOn.includes(d.key), `${d.key} is not on its page`);
      const hits = new Set(searchHits(registry, [], d.label).map((h) => h.id));
      assert.ok(treeOf(registry, [], hits).find((r) => r.scope === scope)!.pages.some((p) => p.area === d.area), `${d.key}: its hit hides its page`);
    }
  }
});

test("the tree has the pages of the plan under each root, in one order", () => {
  const tree = treeOf(registry, [keys]);
  const pages = (scope: SettingScope) => tree.find((r) => r.scope === scope)!.pages.map((p) => p.label);
  assert.deepEqual(pages("user"), ["Darstellung", "Zeichnen", "Ordner", "Symbolbibliotheken", "KI", "Tastenkürzel"]);
  assert.deepEqual(pages("company"), ["Firma", "Blätter und Formulare", "Zeichnungsstil", "Symbole", "Kennzeichnung", "Revisionen", "Prüfungen", "Automation", "Elektro"]);
  assert.deepEqual(pages("project"), ["Allgemein", "Kennzeichnung", "Darstellung", "Revisionen", "Prüfungen", "Automation", "Elektro"]);
  // a plug-in brings its page under its root only
  const admin: Extra = { id: "extra.standard_admin", area: "general", scope: "company", label: "Version", synonyms: [], section: "" };
  assert.equal(treeOf(registry, [admin]).find((r) => r.scope === "company")!.pages[0].label, "Allgemein");
  assert.deepEqual(firstPage(tree), tree[0].pages[0]);
  assert.equal(firstPage(tree, "project")!.area, "general");
  // a search keeps only the roots and pages with a hit
  const hits = new Set(searchHits(registry, [keys], "fang").map((h) => h.id));
  const found = treeOf(registry, [keys], hits);
  assert.ok(found.length > 0 && found.every((r) => r.pages.length > 0));
  assert.ok(found.every((r) => r.pages.every((p) => pageDefs(registry, p).some((d) => hits.has(d.key)))));
  assert.deepEqual(treeOf(registry, [keys], new Set()), []);
  assert.equal(pageId({ scope: "company", area: "revisions" }), "company/revisions");
});

test("a page shows every group with a title, basic rows before expert rows inside a group", () => {
  const drawing = pageLayout(registry, [], { scope: "user", area: "drawing", label: "Zeichnen" });
  assert.deepEqual(drawing.map((g) => g.title), ["Raster und Fang", "Bearbeiten"], "each group once");
  for (const g of drawing) {
    const levels = g.items.map((i) => (i.kind === "def" ? i.def.level : "basis"));
    assert.deepEqual(levels, [...levels].sort(), `${g.title}: basis before experte`);
  }
  const mixed = pageLayout([make("a.x", { level: "experte" }), make("a.b"), make("a.y", { level: "experte" }), make("a.c")], [], { scope: "company", area: "drawing", label: "Zeichnen" });
  assert.deepEqual(mixed[0].items.map((i) => (i.kind === "def" ? i.def.key : "")), ["a.b", "a.c", "a.x", "a.y"], "registry order kept within a level");
  // a single group keeps its title; a group without a name takes the page name
  assert.deepEqual(pageLayout([make("a.b"), make("a.c")], [], { scope: "company", area: "drawing", label: "Zeichnen" }).map((g) => g.title), ["Raster und Fang"]);
  assert.deepEqual(pageLayout([make("a.b", { section: "" })], [], { scope: "company", area: "drawing", label: "Zeichnen" }).map((g) => g.title), ["Zeichnen"]);
  // plug-ins before and after the settings, a search shows only the hits and keeps their group title
  const access: Extra = { id: "x.access", area: "drawing", scope: "company", label: "Zugang", synonyms: [], section: "Zugang", first: true };
  const voice: Extra = { id: "x.voice", area: "drawing", scope: "company", label: "Sprache", synonyms: [], section: "Sprache" };
  const both = pageLayout([make("a.b")], [voice, access], { scope: "company", area: "drawing", label: "Zeichnen" });
  assert.deepEqual(both.map((g) => g.title), ["Zugang", "Raster und Fang", "Sprache"]);
  const hit = pageLayout([make("a.b"), make("a.c")], [voice], { scope: "company", area: "drawing", label: "Zeichnen" }, new Set(["a.c"]));
  assert.deepEqual(hit.map((g) => g.title), ["Raster und Fang"]);
  assert.deepEqual(hit.flatMap((g) => g.items).map((i) => (i.kind === "def" ? i.def.key : i.extra.id)), ["a.c"]);
});

test("the search marks what it found, umlauts and case as typed", () => {
  const on = (text: string, q: string) => marks(text, q).filter((m) => m.hit).map((m) => m.text);
  assert.deepEqual(on("Rasterweite", "raster"), ["Raster"]);
  assert.deepEqual(on("Schriftgrösse des Logos", "groesse logo"), ["grösse", "Logo"]);
  assert.deepEqual(on("Groesse", "grösse"), ["Groesse"]);
  assert.deepEqual(marks("Fangradius", ""), [{ text: "Fangradius", hit: false }]);
  assert.equal(marks("Kanäle frei", "kanale").map((m) => m.text).join(""), "Kanäle frei", "nothing is lost");
});

test("deep links resolve scope and page from the setting or the plug-in", () => {
  const grid = resolveTarget(registry, [], { key: "sheet.grid" }, "project");
  assert.deepEqual([grid.scope, grid.area, grid.key], ["user", "drawing", "sheet.grid"]);
  assert.equal(resolveTarget(registry, [], { key: "tags.pattern", scope: "company" }, "user").scope, "project", "a scope the setting does not have is replaced");
  assert.equal(resolveTarget(registry, [], { key: "norm.required_documents" }, "company").scope, "company");
  assert.equal(resolveTarget(registry, [], { key: "norm.required_documents" }, "project").scope, "project", "the current root wins when it has the setting");
  assert.deepEqual(resolveTarget(registry, [], { key: "gibt.es.nicht", scope: "company" }, "user"), { scope: "company", area: null, key: null });
  assert.deepEqual(resolveTarget(registry, [keys], { key: "extra.keys" }, "company"), { scope: "user", area: "keys", key: "extra.keys" }, "a plug-in is found by its id");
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
  assert.match(readOnlyNote("company", user), /^Nur lesbar/);
  assert.equal(readOnlyNote("project", { manager: true, project: false }), "Kein Projekt geöffnet");
  assert.equal(readOnlyNote("user", user), "");
  assert.equal(readOnlyNote("company", manager), "");
});

test("a reset takes the company's and the project's value away and gives the user the default", () => {
  const d = make("sheet.grid", { default: 5, value: 8 });
  assert.equal(resetValue(d, "user"), 5);
  assert.equal(resetValue(d, "company"), null);
  assert.equal(resetValue(d, "project"), null);
  assert.deepEqual(userPatch("sheet.grid", 5), { sheet: { grid: 5 } });
});

test("a value reads as one short text for the reset", () => {
  const grid = registry.find((d) => d.key === "sheet.grid")!;
  assert.equal(valueText(grid, 0), "Wie das Blatt");
  assert.equal(valueText(grid, 2.5), "2,5 pt");
  assert.equal(valueText(registry.find((d) => d.key === "sheet.pin_snap")!, true), "ein");
  assert.equal(valueText(registry.find((d) => d.key === "tags.rule")!, "pfad"), "Nach Blatt und Pfad");
  assert.equal(valueText(registry.find((d) => d.key === "plc.spare_channels")!, 2), "2 Kanäle");
  assert.equal(valueText(make("x.t", { kind: { type: "text" } }), ""), "leer");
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

test("help that only repeats the label is not shown", () => {
  assert.equal(usefulHelp("Revisionswolken", "Revisionswolken."), "");
  assert.equal(usefulHelp("Stellen des Zahlenindex", ""), "");
  assert.equal(usefulHelp("Revisionsindex", "Zahlen oder Buchstaben für den Index."), "Zahlen oder Buchstaben für den Index.");
});

test("advanced settings collapse only when a group has everyday controls and no search or link", () => {
  const basic = { kind: "def" as const, def: registry.find((d) => d.level !== "experte")! };
  const expert = { kind: "def" as const, def: registry.find((d) => d.level === "experte" && d.preview !== "grid")! };
  const plugin = { kind: "extra" as const, extra: keys };
  const grid = { kind: "def" as const, def: registry.find((d) => d.key === "sheet.grid_style")! };
  assert.deepEqual(splitGroup([basic, grid, expert], false), { main: [grid, basic], advanced: [expert] });
  const items = [basic, plugin, expert];
  assert.deepEqual(splitGroup(items, false), { main: [basic, plugin], advanced: [expert] });
  assert.deepEqual(splitGroup(items, true), { main: items, advanced: [] });
  assert.deepEqual(splitGroup([expert], false, true), { main: [], advanced: [expert] });
  assert.deepEqual(splitGroup([expert], false), { main: [expert], advanced: [] });
});
