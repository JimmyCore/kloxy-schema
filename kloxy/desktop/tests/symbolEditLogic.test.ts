// Logic of the symbol editor (src/symbols/symbolEditLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import type { DrawFor, EditState, SaveState } from "../src/symbols/symbolEditLogic.ts";
import type { DrawField, DrawShape, Pin, SymKind, SymRow } from "../src/symbols/ipcLibrary.ts";
import type { SymPlace } from "../src/symbols/ipc.ts";
import type { SymKindOf, SymRole } from "../src/symbols/symbolKinds.ts";

register("./tsResolve.mjs", import.meta.url);
const {
  canSaveSelection,
  cleanLetter,
  concreteKind,
  copyState,
  devicesLabel,
  drawDirty,
  drawSaveAsNewInput,
  drawSaveInput,
  drawTitle,
  editInput,
  editState,
  emptyListText,
  familyValue,
  freePinName,
  kindFromSelect,
  kindLabel,
  kindLetter,
  kindRow,
  kindSelectValue,
  libArgOf,
  RAW_KIND,
  nextPin,
  patchPin,
  placeDirty,
  placeFields,
  placeInput,
  replaceArg,
  saveInput,
  sourceText,
  wordList,
} = await import("../src/symbols/symbolEditLogic.ts");
const { GRAPHIC } = await import("../src/symbols/symbolKinds.ts");

const pin = (name: string, x = 0, y = 0): Pin => ({ name, x, y });

test("a new pin gets the smallest free number", () => {
  assert.equal(freePinName([]), "1");
  assert.equal(freePinName([{ name: "1" }, { name: "2" }]), "3");
  assert.equal(freePinName([{ name: "1" }, { name: "3" }]), "2", "a gap from deleting a middle pin is filled");
  assert.equal(freePinName([{ name: "A1" }, { name: "A2" }]), "1", "named pins do not count");
});

test("a new pin sits 20 right of the last one", () => {
  assert.deepEqual(nextPin([]), { name: "1", x: 0, y: 0 });
  assert.deepEqual(nextPin([pin("1", 10, 5), pin("2", 30, 8)]), { name: "3", x: 50, y: 8 });
  const pins = [pin("1", 0, 0), pin("2", 5, 5)];
  assert.deepEqual(patchPin(pins, 1, { x: 9 }), [pin("1", 0, 0), pin("2", 9, 5)]);
  assert.deepEqual(pins[1], pin("2", 5, 5), "the input stays untouched");
  assert.deepEqual(patchPin(pins, 5, { x: 1 }), pins, "an unknown index changes nothing");
});

const kind = (key: string, role: SymRole, family: string, o: Partial<SymKind> = {}): SymKind => ({ key, label: key, role, family, letter: "", letter_free: false, fields: [], pins_min: 0, pins_max: null, ...o });
const kinds = [kind("geraet", "main", "Ger_*", { letter: "M", letter_free: true }), kind("klemme", "main", "Kle_X"), kind("klemme.folgende", "part", "Kle_X"), kind("grafik", "other", "")];
const k = (role: SymRole, family: string): SymKindOf => ({ role, family });

test("kind rows: same role and family, or a family with a letter wildcard", () => {
  assert.equal(kindRow(kinds, k("main", "Kle_X"))?.key, "klemme");
  assert.equal(kindRow(kinds, k("part", "Kle_X"))?.key, "klemme.folgende", "the role tells first and further terminal apart");
  assert.equal(kindRow(kinds, k("main", " Kle_X "))?.key, "klemme", "trimmed");
  assert.equal(kindRow(kinds, k("main", "Ger_K"))?.key, "geraet");
  assert.equal(kindRow(kinds, k("linked", "Ger_K")), undefined, "another role is another kind");
  assert.equal(kindRow(kinds, k("main", "Ger_KK")), undefined, "one letter only");
  assert.equal(kindRow(kinds, k("main", "Ger_")), undefined);
  assert.equal(kindRow(kinds, k("main", "XYZ")), undefined);
  assert.equal(kindRow(kinds, GRAPHIC)?.key, "grafik");
});

test("kind letters", () => {
  const dev = kinds[0];
  assert.deepEqual(concreteKind(dev, ""), k("main", "Ger_M"), "the table's own letter");
  assert.deepEqual(concreteKind(dev, "B"), k("main", "Ger_B"));
  assert.deepEqual(concreteKind(kinds[1], "B"), k("main", "Kle_X"), "no wildcard, no letter");
  assert.equal(kindLetter(dev, k("main", "Ger_K")), "K");
  assert.equal(kindLetter(dev, k("main", "Ger_")), "");
  assert.equal(kindLetter(kinds[1], k("main", "Kle_X")), "", "a kind without a free letter");
  assert.equal(kindLetter(undefined, k("main", "Ger_K")), "");
  assert.equal(kindLetter(dev, null), "");
  assert.equal(cleanLetter("k1b"), "KB");
  assert.equal(cleanLetter("é-"), "");
});

test("the kind select maps in both directions", () => {
  const odd = k("linked", "Exo_X");
  assert.equal(kindSelectValue(null, undefined, "__auto"), "__auto");
  assert.equal(kindSelectValue(k("main", "Kle_X"), kinds[1], "__auto"), "klemme");
  assert.equal(kindSelectValue(odd, undefined, "__auto"), RAW_KIND, "a kind outside the table has its own entry");
  assert.equal(kindFromSelect(kinds, "__auto", "__auto", odd), null);
  assert.deepEqual(kindFromSelect(kinds, "geraet", "__auto", odd), k("main", "Ger_M"));
  assert.deepEqual(kindFromSelect(kinds, "klemme.folgende", "__auto", null), k("part", "Kle_X"));
  assert.deepEqual(kindFromSelect(kinds, RAW_KIND, "__auto", odd), odd, "its own entry keeps it");
});

test("kind names for lists", () => {
  assert.equal(kindLabel(kinds, k("main", "Ger_B")), "geraet B", "a device names its letter");
  assert.equal(kindLabel(kinds, k("main", "Kle_X")), "klemme");
  assert.equal(kindLabel(kinds, GRAPHIC), "grafik");
  assert.equal(kindLabel([], GRAPHIC), "Grafik");
  assert.equal(kindLabel(kinds, k("linked", "Exo_X")), "Exo_X Verweis", "outside the table: family and role");
});

const place = (o: Partial<SymPlace> = {}): SymPlace => ({ fach: "antriebe", auto: "schutz", set: true, words: ["Pumpe", "Ventilator"], familie: "", variante: "", family: "", variant: "", variants: [], ...o });

test("word list", () => {
  assert.deepEqual(wordList("Pumpe, Ventilator;  Lüfter ,,"), ["Pumpe", "Ventilator", "Lüfter"]);
  assert.deepEqual(wordList(""), []);
  assert.deepEqual(wordList(" , "), []);
});

test("classification form: from the core, dirty check, request", () => {
  const f = placeFields(place());
  assert.deepEqual(f, { fach: "antriebe", words: "Pumpe, Ventilator", family: "", alone: false, variant: "" });
  assert.equal(placeDirty(place(), f), false);
  assert.equal(placeDirty(place(), { ...f, words: "Pumpe,Ventilator" }), false, "spacing of the words does not matter");
  assert.equal(placeDirty(place(), { ...f, words: "Pumpe" }), true);
  assert.equal(placeDirty(place(), { ...f, fach: "" }), true);
  assert.equal(placeDirty(place(), { ...f, family: " Schuetz " }), true);
  assert.equal(placeDirty(place({ familie: "Schuetz" }), { ...f, family: " Schuetz " }), false, "the family is trimmed");
  assert.equal(placeDirty(place(), { ...f, variant: "-11" }), true);
  assert.equal(placeDirty(place(), { ...f, variant: "  " }), false);
  // not set in the companion file: the group shows empty
  const auto = placeFields(place({ set: false }));
  assert.equal(auto.fach, "");
  assert.equal(placeDirty(place({ set: false }), auto), false);
  // alone
  const alone = placeFields(place({ familie: "-" }));
  assert.deepEqual([alone.alone, alone.family], [true, ""]);
  assert.equal(placeDirty(place({ familie: "-" }), alone), false);
  assert.equal(familyValue({ alone: true, family: "x" }), "-");
  assert.equal(familyValue({ alone: false, family: " x " }), "x");
  assert.deepEqual(placeInput({ fach: "schutz", words: "a, b", family: " K ", alone: false, variant: " -10 " }), { fach: "schutz", words: ["a", "b"], familie: "K", variante: "-10" });
  assert.deepEqual(placeInput({ fach: "", words: "", family: "x", alone: true, variant: "" }), { fach: "", words: [], familie: "-", variante: "" });
});

const row = (o: Partial<SymRow> = {}): SymRow => ({ id: "FE1", name: "Motor", kind: k("main", "Ger_M"), group: "E", group_name: "Eigene", device: true, pins: [pin("1", 0, 0), pin("2", 0, 20)], article_group: "M3", fields: 4, frame: [0, 0, 1, 1], ...o });

test("edit state copies the pins", () => {
  const s = row();
  const ed = editState(s);
  assert.deepEqual(ed, { id: "FE1", name: "Motor", group: "E", groupName: "Eigene", kind: k("main", "Ger_M"), typ: "M3", pins: s.pins });
  ed.pins[0].x = 99;
  assert.equal(s.pins[0].x, 0, "editing does not touch the library list");
});

test("the library to write to", () => {
  assert.equal(libArgOf(null), "");
  assert.equal(libArgOf({ editable: true, library: "C:/firma.ewl", company_library: "C:/firma.ewl" }), "", "the company library is the default");
  assert.equal(libArgOf({ editable: true, library: "C:/andere.ewl", company_library: "C:/firma.ewl" }), "C:/andere.ewl");
  assert.equal(libArgOf({ editable: false, library: "C:/grund.ewl", company_library: "C:/firma.ewl" }), "", "read-only libraries are never written");
});

test("the edit request sends the group and article group only when they changed", () => {
  const sel = row();
  const ed: EditState = editState(sel);
  assert.deepEqual(editInput(ed, sel, ""), { id: "FE1", name: "Motor", group: null, group_name: "Eigene", kind: k("main", "Ger_M"), pins: ed.pins, library: "", typ: null });
  const moved = editInput({ ...ed, group: "F", typ: "M5", name: "Neu" }, sel, "C:/lib.ewl");
  assert.equal(moved.group, "F");
  assert.equal(moved.typ, "M5");
  assert.equal(moved.name, "Neu");
  assert.equal(moved.library, "C:/lib.ewl");
  assert.equal(editInput({ ...ed, typ: "" }, sel, "").typ, "", "clearing the article group is a change");
});

test("a copy and the save request", () => {
  const ov = { groups: [{ code: "E", name: "Eigene" }] };
  const sv = copyState({ id: "FE1", name: "Motor" }, ov);
  assert.deepEqual(sv, { name: "Motor (Kopie)", group: "E", groupName: "Eigene Symbole", kind: null, pins: [], source: "FE1", anchor: "oben", fields: false });
  assert.equal(copyState({ id: "FE1", name: "Motor" }, { groups: [{ code: "G", name: "G" }] }).group, "", "no own group in the library");
  assert.equal(copyState({ id: "FE1", name: "Motor" }, null).group, "");
  assert.equal(saveInput(sv, "").pins, null, "no pins: those of the source");
  assert.deepEqual(saveInput({ ...sv, pins: [pin("1")] }, "C:/lib.ewl").pins, [pin("1")]);
  assert.equal(saveInput(sv, "C:/lib.ewl").library, "C:/lib.ewl");
});

test("saving the selection needs a name, a source and a writable library", () => {
  const sv = (o: Partial<SaveState> = {}) => ({ name: "Neu", source: "", ...o });
  assert.equal(canSaveSelection(sv(), "geraet", true), true);
  assert.equal(canSaveSelection(sv(), "formen", true), true);
  assert.equal(canSaveSelection(sv(), "nichts", true), false, "nothing selected");
  assert.equal(canSaveSelection(sv({ source: "FE1" }), "nichts", true), true, "a source symbol replaces the selection");
  assert.equal(canSaveSelection(sv({ name: "  " }), "geraet", true), false);
  assert.equal(canSaveSelection(sv(), "geraet", false), false, "read-only library");
  assert.equal(canSaveSelection(sv(), undefined, true), false);
});

test("texts of the tabs", () => {
  assert.equal(sourceText({ kind: "geraet", symbol_id: "FE1", shapes: 0 }), "Gerät FE1: Zeichnung, Felder und Anschlüsse werden kopiert");
  assert.equal(sourceText({ kind: "formen", symbol_id: null, shapes: 7 }), "7 Formen aus dem Blatt, Einfügepunkt oben in der Mitte");
  assert.match(sourceText({ kind: "nichts", symbol_id: null, shapes: 0 }), /^Nichts gewählt/);
  assert.match(sourceText(undefined), /^Nichts gewählt/);
  assert.equal(emptyListText({ total: 0, editable: true, company_exists: false }, ""), "Die Firmenbibliothek entsteht beim ersten Speichern.");
  assert.equal(emptyListText({ total: 0, editable: true, company_exists: true }, ""), "Keine Symbole.");
  assert.equal(emptyListText({ total: 0, editable: false, company_exists: false }, ""), "Keine Symbole.");
  assert.equal(emptyListText({ total: 12, editable: true, company_exists: true }, "xyz"), "Nichts gefunden.");
  assert.equal(emptyListText({ total: 0, editable: true, company_exists: false }, "xyz"), "Nichts gefunden.", "a search that finds nothing");
  assert.equal(devicesLabel(1), "1 Gerät");
  assert.equal(devicesLabel(0), "0 Geräte");
  assert.equal(devicesLabel(5), "5 Geräte");
  assert.equal(replaceArg("OLD", "NEW", ""), "aktion=ersetzen;alt=OLD;id=NEW");
  assert.equal(replaceArg("A", "A", "C:/lib.ewl"), "aktion=ersetzen;alt=A;id=A;bibliothek=C:/lib.ewl");
});

const draw = (o: Partial<DrawFor> = {}): DrawFor => ({ id: "FE1", name: "Motor", own: true, lib: "", template: "", kind: k("main", "Ger_M"), typ: "M3", kind0: k("main", "Ger_M"), typ0: "M3", ...o });
const shape = { src: null, kind: "line" } as DrawShape;
const field = { field: "tag" } as DrawField;
const doc = { pins: [pin("1")], shapes: [shape], fields: [field] };

test("the drawing is dirty when anything changed", () => {
  const clean = { shapes: false, pins: false, fields: false };
  assert.equal(drawDirty(clean, draw()), false);
  assert.equal(drawDirty(clean, null), false);
  assert.equal(drawDirty({ ...clean, shapes: true }, null), true);
  assert.equal(drawDirty({ ...clean, pins: true }, draw()), true);
  assert.equal(drawDirty({ ...clean, fields: true }, draw()), true);
  assert.equal(drawDirty(clean, draw({ kind: k("main", "Kle_X") })), true, "a changed kind counts");
  assert.equal(drawDirty(clean, draw({ kind: k("main", "Ger_M") })), false, "an equal kind is no change");
  assert.equal(drawDirty(clean, draw({ kind: k("part", "Ger_M") })), true, "nor is the role alone");
  assert.equal(drawDirty(clean, draw({ typ: "" })), true, "so does a changed article group");
});

test("the title above the drawing surface", () => {
  const ks = [{ key: "geraet", label: "Gerät" }];
  assert.equal(drawTitle(draw(), false, ks), "FE1 Motor");
  assert.equal(drawTitle(draw({ own: false }), true, ks), "FE1 Motor (nur lesbar: als neues Symbol speichern), geändert");
  assert.equal(drawTitle(draw({ id: "", template: "geraet" }), false, ks), "Neues Symbol: Gerät");
  assert.equal(drawTitle(draw({ id: "", template: "unbekannt" }), false, ks), "Neues Symbol: unbekannt");
  assert.equal(drawTitle(draw({ id: "", template: "" }), true, ks), "Neues Symbol, geändert");
  assert.equal(drawTitle(null, false, ks), "Neues Symbol");
});

test("saving a drawing sends only what changed", () => {
  const same = drawSaveInput(draw(), doc, { shapes: false, fields: false });
  assert.deepEqual(same, { id: "FE1", name: null, group: null, group_name: "", kind: null, pins: doc.pins, draw: null, field_boxes: null, typ: null, library: "" });
  const changed = drawSaveInput(draw({ kind: k("main", "Kle_X"), typ: "X", lib: "C:/lib.ewl" }), doc, { shapes: true, fields: true });
  assert.deepEqual(changed.kind, k("main", "Kle_X"));
  assert.equal(changed.typ, "X");
  assert.equal(changed.draw, doc.shapes);
  assert.equal(changed.field_boxes, doc.fields);
  assert.equal(changed.library, "C:/lib.ewl");
});

test("saving a drawing as a new symbol", () => {
  const ov = { groups: [{ code: "E", name: "Eigene" }] };
  // a symbol of the library as the base: its fields stay
  const fromSymbol = drawSaveAsNewInput(draw(), doc, "Kopie", ov, "");
  assert.deepEqual([fromSymbol.source, fromSymbol.fields, fromSymbol.field_boxes, fromSymbol.kind, fromSymbol.typ, fromSymbol.group], ["FE1", false, doc.fields, k("main", "Ger_M"), "M3", "E"]);
  // a new empty drawing without fields gets the usual ones
  const blank = drawSaveAsNewInput(draw({ id: "", kind: GRAPHIC, typ: "" }), { ...doc, fields: [] }, "Neu", ov, "C:/lib.ewl");
  assert.deepEqual([blank.fields, blank.field_boxes, blank.kind, blank.typ, blank.source, blank.library], [true, null, null, null, "", "C:/lib.ewl"]);
  // a template brings its own fields: none are added, the kind is kept even when empty
  const fromTemplate = drawSaveAsNewInput(draw({ id: "", template: "geraet", kind: GRAPHIC }), { ...doc, fields: [] }, "Neu", ov, "");
  assert.deepEqual([fromTemplate.fields, fromTemplate.template, fromTemplate.kind], [false, "geraet", GRAPHIC]);
  // no drawing target at all
  const none = drawSaveAsNewInput(null, doc, "Neu", null, "");
  assert.deepEqual([none.kind, none.source, none.template, none.group, none.fields], [null, "", "", "", false]);
  assert.equal(none.draw, doc.shapes);
});
