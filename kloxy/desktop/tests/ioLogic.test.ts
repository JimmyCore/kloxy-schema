// Logic of the I/O and principle windows (src/plant/ioLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  aggregateArg,
  aggregateBlocked,
  assignArg,
  channelHint,
  channelLabel,
  channelOption,
  columnBad,
  controllerOption,
  countsText,
  csvName,
  datapointLine,
  defaultParams,
  excelArg,
  filterProducts,
  filterTypes,
  firstBad,
  firstFreePin,
  firstSheet,
  fold,
  initialChannel,
  initialPage,
  matches,
  mediaGroups,
  moduleArg,
  numberBad,
  paramLabel,
  paramLine,
  pickCode,
  pipeArg,
  productTypeLabel,
  productsOf,
  reconCounts,
  refPage,
  sampleBorder,
  sheetsArg,
  val,
} from "../src/plant/ioLogic.ts";
import type { AggregateChoice, AggregateType, ChannelInfo, ControllerInfo, MediumInfo, Product, ReconFinding } from "../src/plant/ipc_plant.ts";

const k = (pin: string, used = false, device = ""): ChannelInfo => ({ pin, kind: "DI", used, device });
const ctrl = (tag: string, channels: ChannelInfo[], o: Partial<ControllerInfo> = {}): ControllerInfo => ({ tag, name: "Steuergeraet", page: 4, matched: true, counts: [{ kind: "DI", used: 1, total: 8 }, { kind: "DO", used: 0, total: 4 }], channels, ...o });

test("val keeps `;` out of values, fold and matches ignore case, accents and sharp s", () => {
  assert.equal(val(" a;b;c "), "a,b,c");
  assert.equal(fold("Éléphant Straße"), "elephant strasse");
  assert.equal(matches("pumpe heiz", "Heizungs-Pumpe"), true, "words in any order");
  assert.equal(matches("pumpe kuehl", "Heizungs-Pumpe"), false, "every word must occur");
  assert.equal(matches("", "anything"), true);
  assert.equal(matches("  ", ""), true);
  assert.equal(matches("strasse", "Straße 1"), true);
});

test("controller pattern arguments", () => {
  assert.equal(moduleArg("anlegen", "-A1"), "aktion=anlegen;name=-A1");
  assert.equal(moduleArg("entfernen", " -A1;x "), "aktion=entfernen;name=-A1,x");
  assert.equal(moduleArg("aendern", "-A1", " -A2 "), "aktion=aendern;name=-A1;neu=-A2");
});

test("channel texts", () => {
  assert.equal(countsText(ctrl("-A1", [])), "DI 1/8  DO 0/4");
  assert.equal(channelLabel(k("DI1")), "DI1");
  assert.equal(channelLabel(k("DI1", true, "-B1")), "DI1 -B1");
  assert.equal(channelLabel(k("DI1", true)), "DI1");
  assert.equal(channelHint(k("DI1")), "frei: Kanal zuweisen");
  assert.equal(channelHint(k("DI1", true, "-B1")), "belegt: -B1");
  assert.equal(channelHint(k("DI1", true)), "belegt");
  assert.equal(channelOption(k("DI1")), "DI1");
  assert.equal(channelOption(k("DI1", true, "-B1")), "DI1, belegt: -B1");
  assert.equal(controllerOption(ctrl("-A1", [])), "-A1, Steuergeraet (Blatt 4)");
  assert.equal(controllerOption(ctrl("-A1", [], { matched: false })), "-A1, Steuergeraet (Blatt 4), nicht festgelegt");
});

test("the channel the assign window starts with", () => {
  const a = ctrl("-A1", [k("DI1", true), k("DI2")], { matched: false });
  const b = ctrl("-A2", [k("DI1", true)]);
  const c = ctrl("-A3", [k("DI1"), k("DI2")]);
  assert.deepEqual(initialChannel([a, b, c], null), { ctrl: "-A3", pin: "DI1" }, "a designated controller with a free channel comes first");
  assert.deepEqual(initialChannel([a, b], null), { ctrl: "-A1", pin: "DI2" }, "else any with a free channel");
  assert.deepEqual(initialChannel([b], null), { ctrl: "", pin: "" }, "nothing free");
  assert.deepEqual(initialChannel([], null), { ctrl: "", pin: "" });
  assert.deepEqual(initialChannel([a, b, c], { ctrl: "-A1", pin: "DI2" }), { ctrl: "-A1", pin: "DI2" }, "the one asked for");
  assert.deepEqual(initialChannel([a, b, c], { ctrl: "-A9", pin: "DI5" }), { ctrl: "-A3", pin: "DI5" }, "an unknown controller falls back, the pin stays");
  assert.equal(firstFreePin([a, b, c], "-A1"), "DI2");
  assert.equal(firstFreePin([a, b, c], "-A2"), "");
  assert.equal(firstFreePin([a], "nope"), "");
});

test("assign argument", () => {
  assert.equal(assignArg("-A1", "DI2", "-B1", ""), "kanal=-A1:DI2;geraet=-B1");
  assert.equal(assignArg("-A1", "DI2", " -B1 ", " 2 "), "kanal=-A1:DI2;geraet=-B1;anschluss=2");
  assert.equal(assignArg("-A1", "DI2", "-B1", "   "), "kanal=-A1:DI2;geraet=-B1", "a blank pin is no pin");
});

test("sheets and export", () => {
  assert.equal(firstBad(""), false);
  assert.equal(firstBad(" 12 "), false);
  assert.equal(firstBad("1a"), true);
  assert.equal(firstBad("-3"), true);
  assert.equal(sheetsArg("", ""), "");
  assert.equal(sheetsArg("C:/forms/a;b.ewf", " 50 "), "form=C:/forms/a,b.ewf;erstes=50");
  assert.equal(sheetsArg("", "7"), "erstes=7");
  assert.equal(firstSheet("", 12), 12);
  assert.equal(firstSheet(" 50", 12), 50);
  assert.equal(excelArg(""), "");
  assert.equal(excelArg("C:/x;y/list.csv"), "pfad=C:/x,y/list.csv");
  assert.equal(csvName("Halle.ewf"), "Halle_E-A-Liste.csv");
  assert.equal(csvName("C:\\a.b\\Halle"), "C:\\a.b\\Halle_E-A-Liste.csv", "a dot in a folder is no extension");
  assert.equal(csvName("Halle.v2.pdf"), "Halle.v2_E-A-Liste.csv");
});

const choice = (code: string, o: Partial<AggregateChoice> = {}): AggregateChoice => ({ code, name: code, type_id: null, version: 1, params: [], symbol: null, ...o });

test("aggregate window starting values", () => {
  const cs = [choice("AHU"), choice("PMP")];
  assert.equal(pickCode(cs, "PMP"), "PMP");
  assert.equal(pickCode(cs, "XXX"), "AHU");
  assert.equal(pickCode(cs, null), "AHU");
  assert.equal(pickCode([], "PMP"), "");
  const pages = [{ num: 2 }, { num: 5 }];
  assert.equal(initialPage(pages, 5), "5");
  assert.equal(initialPage(pages, 3), "");
  assert.equal(refPage("2", pages, 5), 2, "the chosen sheet");
  assert.equal(refPage("", pages, 5), 5, "the current sheet");
  assert.equal(refPage("", pages, 3), 2, "the first sheet");
  assert.equal(refPage("", [], 3), 0);
  assert.deepEqual(defaultParams(choice("A", { params: [{ key: "p", label: "P", default: "10" }, { key: "q", label: "Q" }, { key: "r", label: "R", default: null }] })), { p: "10", q: "", r: "" });
});

test("products of a type", () => {
  const p = (id: string, type: string) => ({ id, aggregate_type: type, maker: "", typ: "" }) as Product;
  const all = [p("1", "t1"), p("2", "t2"), p("3", "t1")];
  assert.deepEqual(productsOf(all, choice("A", { type_id: "t1" })).map((x) => x.id), ["1", "3"]);
  assert.deepEqual(productsOf(all, choice("A", { type_id: null })), [], "a built-in type has no products");
  assert.deepEqual(productsOf(all, undefined), []);
});

test("column and number validation", () => {
  assert.equal(columnBad("", "x", 5), false, "without a sheet the column does not matter");
  assert.equal(columnBad("3", "2", 5), false);
  assert.equal(columnBad("3", "5", 5), false);
  assert.equal(columnBad("3", "6", 5), true, "beyond the columns");
  assert.equal(columnBad("3", "0", 5), true);
  assert.equal(columnBad("3", "abc", 5), true);
  assert.equal(columnBad("3", "99", null), false, "columns unknown");
  assert.equal(numberBad(""), false);
  assert.equal(numberBad("12"), false);
  assert.equal(numberBad("1234"), false);
  assert.equal(numberBad("12345"), true);
  assert.equal(numberBad("1a"), true);
});

test("aggregate argument", () => {
  const f = { choice: choice("AHU", { type_id: "uuid-1", params: [{ key: "flow", label: "F" }, { key: "mode", label: "M" }] }), name: " Lueftung ", page: "", column: "1", anl: " A1 ", num: " 7 ", numSet: false, params: { flow: " 500 ", mode: "  " }, product: "" };
  assert.equal(aggregateArg(f), "typ=uuid-1;name=Lueftung;anlage=A1;param.flow=500", "no sheet: the plant is named, the proposed number is not sent, blank params are skipped");
  assert.equal(aggregateArg({ ...f, numSet: true, product: "p;1" }), "typ=uuid-1;name=Lueftung;anlage=A1;nummer=7;param.flow=500;produkt=p,1");
  assert.equal(aggregateArg({ ...f, page: "3", column: "2" }), "typ=uuid-1;name=Lueftung;param.flow=500;blatt=3;spalte=2", "with a sheet the plant is the sheet's");
  assert.equal(aggregateArg({ ...f, choice: choice("PMP"), name: "", anl: "", params: {} }), "typ=PMP", "a built-in type goes by its code");
});

test("the aggregate window blocks creating until it can", () => {
  const ok = { hasChoice: true, def: { anl: "A", num: "1", name: "", columns: 4 }, colBad: false, numBad: false, page: "", anl: "A1" };
  assert.equal(aggregateBlocked(ok), false);
  assert.equal(aggregateBlocked({ ...ok, hasChoice: false }), true);
  assert.equal(aggregateBlocked({ ...ok, def: null }), true);
  assert.equal(aggregateBlocked({ ...ok, colBad: true }), true);
  assert.equal(aggregateBlocked({ ...ok, numBad: true }), true);
  assert.equal(aggregateBlocked({ ...ok, anl: "  " }), true, "no sheet and no plant");
  assert.equal(aggregateBlocked({ ...ok, anl: "", page: "3" }), false, "a sheet brings its plant");
  assert.equal(paramLabel({ label: "Durchfluss", unit: "m3/h" }), "Durchfluss (m3/h)");
  assert.equal(paramLabel({ label: "Name" }), "Name");
});

const finding = (severity: ReconFinding["severity"]): ReconFinding => ({ anl: "", tag: "", aggregate: null, severity, kind: "", text: "", pages: [], actions: [] });

test("reconciliation counts", () => {
  assert.deepEqual(reconCounts([finding("warnung"), finding("hinweis"), finding("hinweis")]), { warn: 1, notes: 2 });
  assert.deepEqual(reconCounts([]), { warn: 0, notes: 0 });
});

const type = (id: string, o: Partial<AggregateType> = {}): AggregateType => ({ id, version: 1, status: "released", changed_at: "", changed_by: "", code: "AHU", name: "Lueftungsgeraet", trades: ["HLK"], params: [{ key: "f", label: "Volumenstrom", unit: "m3/h" }], datapoints: [{ function: "X", channel: "AI", text: "Zulufttemperatur", required: true }], ...o });
const product = (id: string, o: Partial<Product> = {}): Product => ({ id, version: 1, status: "released", changed_at: "", changed_by: "", maker: "Belimo", typ: "LM24A", aggregate_type: "t1", data: {}, ...o });

test("catalog search looks at names, parameters and data points", () => {
  const types = [type("t1"), type("t2", { code: "PMP", name: "Pumpe", trades: ["Sanitaer"], params: [], datapoints: [], note: "Umwaelzpumpe" })];
  assert.deepEqual(filterTypes(types, "").map((t) => t.id), ["t1", "t2"]);
  assert.deepEqual(filterTypes(types, "zuluft").map((t) => t.id), ["t1"], "a data point text");
  assert.deepEqual(filterTypes(types, "volumenstrom hlk").map((t) => t.id), ["t1"], "words from different fields");
  assert.deepEqual(filterTypes(types, "umwaelz").map((t) => t.id), ["t2"], "the note");
  assert.deepEqual(filterTypes(types, "nope"), []);
  const products = [product("p1"), product("p2", { maker: "Siemens", typ: "GDB", article_no: "S55", aggregate_type: "t2" })];
  assert.deepEqual(filterProducts(products, "s55").map((p) => p.id), ["p2"]);
  assert.deepEqual(filterProducts(products, "belimo lm24").map((p) => p.id), ["p1"]);
  assert.equal(productTypeLabel(products[1], types), "PMP Pumpe");
  assert.equal(productTypeLabel(product("p3", { aggregate_type: "gone" }), types), "gone", "an unknown type shows its id");
});

test("catalog lines", () => {
  assert.equal(paramLine({ key: "f", label: "Volumenstrom", unit: "m3/h" }), "Volumenstrom (m3/h): freie Eingabe");
  assert.equal(paramLine({ key: "m", label: "Modus", choices: ["Auto", "Hand"], default: "Auto" }), "Modus: Auto, Hand, Vorgabe Auto");
  assert.equal(paramLine({ key: "m", label: "Modus", choices: [] }), "Modus: freie Eingabe");
  assert.equal(datapointLine({ function: "X", channel: "AI", text: "Zulufttemperatur", required: true }), "Messwert: Zulufttemperatur, erforderlich");
  assert.equal(datapointLine({ function: "S", channel: "DO", text: "Ein/Aus", required: false }), "Schaltbefehl: Ein/Aus");
});

const medium = (name: string, group: string, o: Partial<MediumInfo> = {}): MediumInfo => ({ index: 0, name, short: "", group, color: "#ff0000", size: 3, dash: "solid", ...o });

test("pipe argument and media list", () => {
  assert.equal(pipeArg("Heizwasser", "", false), "medium=Heizwasser");
  assert.equal(pipeArg("Heizwasser", "vor", true), "medium=Heizwasser;pfeil=vor;kuerzel=ja");
  assert.equal(pipeArg("", "vor", true), "medium=", "an ordinary line has no arrow and no code");
  assert.deepEqual(mediaGroups([medium("a", "Wasser"), medium("b", "Luft"), medium("c", "Wasser")]), ["Wasser", "Luft"]);
  assert.equal(sampleBorder(medium("a", "g", { size: 1 })), "2px solid #ff0000", "at least 2 px");
  assert.equal(sampleBorder(medium("a", "g", { size: 9, dash: "dash" })), "4px dashed #ff0000", "at most 4 px");
  assert.equal(sampleBorder(medium("a", "g", { dash: "" })), "3px solid #ff0000");
});
