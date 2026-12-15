// Logic of the settings windows (src/settings/settingsLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  addablePages,
  allowAutoPatch,
  cleanFolderName,
  costLimit,
  EXTRA_KEYS,
  filterKeyRows,
  listSetting,
  flatFolders,
  folderArg,
  foldersError,
  folderTitle,
  keyRows,
  parseSettingNumber,
  pathRowText,
  previewEdits,
  previewIsHint,
  renameArg,
  renameError,
  renameFields,
  ruleArg,
  ruleFields,
  typicalCanInsert,
  typicalError,
  typicalInsertArg,
  typicalPage,
  typicalPickArg,
  typicalPlace,
  typicalPlaceText,
  typicalSummary,
  unsortedText,
  visibleDefs,
  withViews,
} from "../src/settings/settingsLogic.ts";
import type { FolderNode, FolderTree, RawSettings, RenameInfo, RenamePreview, SettingDef, TypicalInfo, TypicalList } from "../src/settings/ipc.ts";

const node = (id: number, name: string, children: FolderNode[] = [], pages: number[] = []): FolderNode => ({
  id,
  name,
  smart: false,
  rule: null,
  rule_text: "",
  pages: pages.map((num) => ({ num, title: `T${num}`, missing: false })),
  children,
});

test("key rows group the commands by id prefix and append the extra keys", () => {
  const rows = keyRows([
    { id: "file.save", label: "Speichern", keys: "Strg+S", desc: "sichern" },
    { id: "edit.undo", label: "Rückgängig", keys: "Strg+Z" },
    { id: "check.run", label: "Prüfen", keys: "F5" },
    { id: "app.x", label: "Sonst", keys: "F9" },
    { id: "view.zoom", label: "ohne Taste" },
  ]);
  assert.deepEqual(rows.slice(0, 4).map((r) => r.group), ["Datei", "Bearbeiten", "Prüfen", "Allgemein"]);
  assert.equal(rows[0].tip, "sichern");
  assert.equal(rows.length, 4 + EXTRA_KEYS.length);
  assert.equal(rows[4], EXTRA_KEYS[0]);
});

test("key row filter needs every word and lists groups once", () => {
  const rows = keyRows([
    { id: "file.save", label: "Speichern", keys: "Strg+S" },
    { id: "file.saveas", label: "Speichern unter", keys: "Strg+Umschalt+S" },
  ]);
  const all = filterKeyRows(rows, "");
  assert.equal(all.shown.length, rows.length);
  const f = filterKeyRows(rows, "  speichern  unter ");
  assert.deepEqual(f.shown.map((r) => r.what), ["Speichern unter"]);
  assert.deepEqual(f.groups, ["Datei"]);
  assert.deepEqual(filterKeyRows(rows, "zzz"), { shown: [], groups: [] });
  // the group name is searchable too
  assert.equal(filterKeyRows(rows, "datei").shown.length, 2);
});

test("custom numbers preserve precision and require the whole entry to be in range", () => {
  const range = { min: 0.5, max: 500 };
  for (const [raw, expected] of [["0,5", 0.5], [" 7.125 ", 7.125], ["5e2", 500]] as const) {
    assert.equal(parseSettingNumber(raw, range), expected);
  }
  for (const raw of ["", "  ", "0", "0,49", "501", "7pt", "1,2.3", "0x10", "NaN", "Infinity"]) {
    assert.equal(parseSettingNumber(raw, range), null, raw);
  }
});

test("cost limit never goes below zero", () => {
  assert.equal(costLimit("2.5"), 2.5);
  assert.equal(costLimit("-3"), 0);
  assert.equal(costLimit(""), 0);
  assert.equal(costLimit("abc"), 0);
});

test("switching automatic off leaves the automatic mode", () => {
  assert.deepEqual(allowAutoPatch(true, "automatisch"), { allow_auto: true });
  assert.deepEqual(allowAutoPatch(false, "automatisch"), { allow_auto: false, mode: "freigabe" });
  assert.deepEqual(allowAutoPatch(false, "fragen"), { allow_auto: false });
});

test("path row shows missing folders and the default", () => {
  assert.deepEqual(pathRowText(["C:\\x"], "C:\\x", "C:\\d"), { gone: true, title: "Ordner fehlt, es gilt die Vorgabe: C:\\x", text: "fehlt: C:\\x" });
  assert.deepEqual(pathRowText([], "C:\\y", "C:\\d"), { gone: false, title: "C:\\y", text: "C:\\y" });
  assert.deepEqual(pathRowText([""], "", "C:\\d"), { gone: false, title: "C:\\d", text: "Vorgabe: C:\\d" });
  assert.equal(pathRowText([], "", "").text, "Vorgabe");
});

const typical = (over: Partial<TypicalList> = {}): TypicalList => ({ typicals: [], plants: [], default_plant: "H1", page: 7, page_is_principle: true, is_project: true, ...over });
const typ: TypicalInfo = { id: "pump", name: "Pumpe", description: "", aggregates: [], pipes: 3, size: [100.4, 49.6] };

test("typical place needs finite numbers", () => {
  assert.equal(typicalPlace(undefined), null);
  assert.equal(typicalPlace({ page: 1, x: NaN, y: 2 }), null);
  assert.deepEqual(typicalPlace({ page: 1, x: 3, y: 2 }), { page: 1, x: 3, y: 2 });
});

test("typical errors", () => {
  assert.equal(typicalError(null, false), "");
  assert.equal(typicalError(typical({ is_project: false }), false), "Typicals gibt es nur in einem Schema, nicht im Einzelblatt.");
  assert.equal(typicalError(typical({ page_is_principle: false }), false), "Blatt 7 ist kein Prinzipschema: Typicals gehören auf ein Prinzip-Blatt.");
  // a place from the pointer lets any sheet pass
  assert.equal(typicalError(typical({ page_is_principle: false }), true), "");
});

test("typical insert needs a typical, a plant and a project", () => {
  assert.equal(typicalCanInsert(typ, "H1", typical()), true);
  assert.equal(typicalCanInsert(undefined, "H1", typical()), false);
  assert.equal(typicalCanInsert(typ, "  ", typical()), false);
  assert.equal(typicalCanInsert(typ, "H1", typical({ is_project: false })), false);
  assert.equal(typicalCanInsert(typ, "H1", null), false);
});

test("typical arguments", () => {
  assert.equal(typicalInsertArg("pump", " H1 ", 7, null), "typ=pump;anlage=H1;blatt=7");
  assert.equal(typicalInsertArg("pump", "H1", 7, { x: 10.5, y: 20 }), "typ=pump;anlage=H1;blatt=7;mitte=10.5,20");
  assert.equal(typicalPickArg("pump", " H1"), "typ=pump;anlage=H1");
  assert.equal(typicalPage({ page: 3 }, typical()), 3);
  assert.equal(typicalPage(null, typical()), 7);
  assert.equal(typicalPage(null, null), 0);
});

test("typical texts", () => {
  assert.equal(typicalSummary(typ), "Aggregate: keine, 3 Rohre, etwa 100 × 50 pt");
  assert.equal(typicalSummary({ ...typ, aggregates: ["A", "B"] }), "Aggregate: A, B, 3 Rohre, etwa 100 × 50 pt");
  assert.equal(typicalPlaceText(2, null), "Blatt 2: unten links");
  assert.equal(typicalPlaceText(2, { x: 10.4, y: 20.6 }), "Blatt 2: Mitte bei 10 / 21");
});

const renameInfo: RenameInfo = {
  is_project: true,
  selected: 2,
  rows: [
    { id: 1, anl: "H1", tag: "M1", code: "M", num: "05", name: "Pumpe" },
    { id: 2, anl: "H1", tag: "M2", code: "M", num: "7", name: "" },
  ],
};

test("rename fields come from the chosen row", () => {
  assert.deepEqual(renameFields(renameInfo, 1), { num: "5", name: "Pumpe" });
  assert.deepEqual(renameFields(renameInfo, 2), { num: "7", name: "" });
  assert.deepEqual(renameFields(renameInfo, null), { num: "", name: "" });
});

test("rename errors and argument", () => {
  assert.equal(renameError(null), "");
  assert.equal(renameError({ ...renameInfo, is_project: false }), "Umbenennen geht nur in einem Schema.");
  assert.equal(renameError({ ...renameInfo, rows: [] }), "Im Schema sind noch keine Aggregate.");
  assert.equal(renameArg(4, " 7 ", "a;b"), "id=4;nummer=7;name=a,b");
});

test("rename preview helpers", () => {
  const p = { ok: false, message: "Nummer und Bezeichnung fehlen", edits: [] } as unknown as RenamePreview;
  assert.equal(previewIsHint(p), true);
  assert.equal(previewIsHint({ ...p, message: "Nummer vergeben" }), false);
  const edits = Array.from({ length: 8 }, (_, i) => ({ page: i, old: "a", new: "b" }));
  const r = previewEdits({ ...p, edits });
  assert.equal(r.shown.length, 5);
  assert.equal(r.more, 3);
  assert.equal(previewEdits({ ...p, edits: edits.slice(0, 2) }).more, 0);
});

test("folders flatten in display order with depth", () => {
  const tree = [node(1, "A", [node(2, "A1", [node(3, "A1a")])]), node(4, "B")];
  assert.deepEqual(flatFolders(tree).map((x) => [x.n.id, x.depth]), [[1, 0], [2, 1], [3, 2], [4, 0]]);
  assert.deepEqual(flatFolders([]), []);
});

test("rule fields round trip into the argument", () => {
  const f = ruleFields({ anl: "H1", ort: "", from: 10, to: null, text: "a;b" });
  assert.deepEqual(f, { anl: "H1", ort: "", from: "10", to: "", text: "a;b" });
  assert.equal(ruleArg(f), "anl=H1;ort=;von=10;bis=;text=a,b");
});

test("folder arguments", () => {
  assert.equal(cleanFolderName("  a;b "), "a,b");
  assert.equal(folderArg.create("X"), "aktion=neu;name=X");
  assert.equal(folderArg.create("X", 3), "aktion=neu;name=X;eltern=3");
  assert.equal(folderArg.rename(3, "Y"), "aktion=umbenennen;id=3;name=Y");
  assert.equal(folderArg.remove(3), "aktion=loeschen;id=3");
  const rule = { anl: "H1", ort: "", from: "1", to: "5", text: "" };
  assert.equal(folderArg.smart("S", rule), "aktion=intelligent;name=S;anl=H1;ort=;von=1;bis=5;text=");
  assert.equal(folderArg.rule(3, rule), "aktion=regel;id=3;anl=H1;ort=;von=1;bis=5;text=");
  assert.equal(folderArg.addPage(3, "12"), "aktion=blatt_dazu;id=3;blatt=12");
  assert.equal(folderArg.removePage(3, 12), "aktion=blatt_weg;id=3;blatt=12");
  assert.equal(folderArg.standard, "aktion=standard");
  assert.equal(folderArg.cleanup, "aktion=abgleich;fehlende=ja");
});

test("folder tree texts and addable pages", () => {
  const pages = [1, 2, 3].map((num) => ({ num, title: `T${num}`, missing: false }));
  const cur = node(1, "A", [], [2]);
  const tree: FolderTree = { available: true, roots: [cur], unsorted: [pages[0]], pages, missing: 0 };
  assert.deepEqual(addablePages(tree, cur).map((p) => p.num), [1, 3]);
  assert.equal(unsortedText(tree), "1 von 3 Blättern liegen in keinem Ordner.");
  assert.equal(foldersError(tree), "");
  assert.equal(foldersError({ ...tree, available: false }), "Ordner für Blätter gibt es nur in einem Schema, nicht im Einzelblatt.");
  assert.equal(foldersError(null), "");
  assert.equal(folderTitle(cur), "A");
  assert.equal(folderTitle({ ...cur, smart: true, rule_text: "Anlage H1" }), "A, intelligent: Anlage H1");
});

const def = (key: string, level: "basis" | "experte", kind: SettingDef["kind"], extra: Partial<SettingDef> = {}): SettingDef => ({
  key,
  area: "program",
  level,
  label: key,
  help: "",
  synonyms: [],
  scopes: ["user"],
  lockable: false,
  effect: "view",
  unit: "",
  kind,
  default: null,
  value: null,
  origin: "default",
  locked: false,
  company: null,
  project: null,
  ...extra,
});

test("the simple mode shows the basic settings and a search finds all of them", () => {
  const defs = [
    def("sheet.grid", "basis", { type: "number", min: 1, max: 5, presets: [], automatic: null }, { label: "Rasterweite", synonyms: ["Rasterabstand"] }),
    def("sheet.crosshair", "experte", { type: "choice", options: [] }, { label: "Fadenkreuz", synonyms: ["Zeiger"] }),
  ];
  assert.deepEqual(visibleDefs(defs, true, "").map((d) => d.key), ["sheet.grid"]);
  assert.deepEqual(visibleDefs(defs, false, "").map((d) => d.key), ["sheet.grid", "sheet.crosshair"]);
  assert.deepEqual(visibleDefs(defs, true, "zeiger").map((d) => d.key), ["sheet.crosshair"], "search ignores the level");
});

test("the controls read their views from the registry definitions", () => {
  const num = { type: "number", min: 4, max: 30, presets: [8], automatic: null } as const;
  const choice = { type: "choice", options: [{ value: "a", label: "A" }] } as const;
  const raw = {
    definitions: [def("sheet.grid", "basis", num, { unit: "pt" }), def("sheet.snap_radius_px", "experte", num, { unit: "px" }), ...["numbering.terminal_insert", "ui.scroll", "sheet.grid_style", "sheet.crosshair"].map((k) => def(k, "experte", choice))],
  } as unknown as RawSettings;
  const s = withViews(raw);
  assert.equal(s.numbers["sheet.snap_radius_px"].unit, "px");
  assert.equal(s.choices["ui.scroll"].options[0].label, "A");
  assert.throws(() => withViews({ definitions: [] } as unknown as RawSettings), /sheet.grid/);
});

test("a list setting reads the list of its definition and nothing else", () => {
  const defs = [{ key: "catalog.signal_kinds", value: ["Pt1000", "Bus"] }, { key: "x", value: 3 }] as unknown as SettingDef[];
  assert.deepEqual(listSetting(defs, "catalog.signal_kinds"), ["Pt1000", "Bus"]);
  assert.deepEqual(listSetting(defs, "x"), []);
  assert.deepEqual(listSetting(defs, "missing"), []);
});
