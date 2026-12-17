// Logic of the catalog window (src/catalog/catalogLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  badNumber,
  baseName,
  columnLetter,
  columnMap,
  emptyCatalogText,
  exportMessage,
  firstTypeId,
  headerFromInput,
  importDoneMessage,
  importHint,
  importTotal,
  importWaitText,
  isImportable,
  listError,
  money,
  noProductsText,
  numText,
  paramLabel,
  productHint,
  productProblem,
  productTitle,
  productToSave,
  sampleValue,
  savedMessage,
  toggleSkip,
  typeCodes,
  withData,
} from "../src/catalog/catalogLogic.ts";
import type { CatList, CatType, ImportPreview, ProductInput } from "../src/catalog/ipc.ts";

// the same rule as `toNum` in shell/form.tsx
const parse = (s: string): number | null => {
  const t = s.trim().replace(",", ".");
  if (!t) return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
};

const type = (id: string, status: CatType["status"]): CatType => ({ id, code: id.toUpperCase(), name: id, status, version: 1, products: 0, params: [] });

const product = (o: Partial<ProductInput> = {}): ProductInput => ({ id: "", version: null, maker: "Belimo", typ: "LM24A", aggregate_type: "", article_no: "", supplier: "", price: null, etim: "", datasheet: "", data: {}, signal: "", supply: "", va: null, range: "", symbol: "", terminals: "", status: null, ...o });

const preview = (o: Partial<ImportPreview> = {}): ImportPreview => ({
  preview_id: "test",
  kind: "tabelle",
  file: "liste.xlsx",
  sheets: ["A"],
  sheet: 0,
  header: 0,
  headers: ["Hersteller", "Typ"],
  sample: [["", "x"], ["Belimo", "y"]],
  columns: ["maker", "typ"],
  meanings: [],
  types: [],
  default_code: "",
  price_date: "",
  remembered: false,
  counts: { new: 2, changed: 1, unchanged: 3, skipped: 0 },
  rows: [
    { row: 2, outcome: "neu", title: "a", detail: "" },
    { row: 3, outcome: "geändert", title: "b", detail: "" },
    { row: 4, outcome: "unverändert", title: "c", detail: "" },
    { row: 5, outcome: "neu", title: "d", detail: "" },
  ],
  rows_more: 10,
  articles: 3,
  ...o,
});

test("numbers and prices are shown the Swiss way", () => {
  assert.equal(numText(null), "");
  assert.equal(numText(undefined), "");
  assert.equal(numText(12.5), "12,5");
  assert.equal(numText(0), "0");
  assert.equal(money(null), "");
  assert.equal(money(0), "0.00");
  assert.match(money(1234.5), /^1.234\.50$/);
  assert.equal(baseName("C:\\daten\\liste.xlsx"), "liste.xlsx");
  assert.equal(baseName("/tmp/liste.csv"), "liste.csv");
  assert.equal(baseName("liste"), "liste");
});

test("column letters count like Excel", () => {
  assert.equal(columnLetter(0), "A");
  assert.equal(columnLetter(25), "Z");
  assert.equal(columnLetter(26), "AA");
  assert.equal(columnLetter(27), "AB");
  assert.equal(columnLetter(701), "ZZ");
  assert.equal(columnLetter(702), "AAA");
});

test("a new product starts with the first type that is not discontinued", () => {
  assert.equal(firstTypeId(undefined), "");
  assert.equal(firstTypeId([]), "");
  assert.equal(firstTypeId([type("a", "deprecated"), type("b", "released")]), "b");
  assert.equal(firstTypeId([type("a", "deprecated"), type("b", "deprecated")]), "a");
});

test("the list shows what is wrong and what is missing", () => {
  const data = (problems: string[]): CatList => ({ dir: "d", exists: true, types: [], products: [], total_products: 0, problems });
  assert.equal(listError(null), "");
  assert.equal(listError(data([])), "");
  assert.equal(listError(data(["a", "b", "c", "d"])), "4 Datei(en) nicht lesbar: a; b; c");
  assert.equal(noProductsText(0), "Noch keine Produkte. „Neues Produkt“ oder „Einlesen …“.");
  assert.equal(noProductsText(5), "Nichts gefunden.");
  assert.equal(emptyCatalogText(true), "Der Katalog ist leer.");
  assert.equal(emptyCatalogText(false), "Es gibt noch keinen Katalog.");
  assert.equal(exportMessage(3, "K.csv"), "3 Produkte nach K.csv geschrieben.");
});

test("the product form names its problem", () => {
  assert.equal(badNumber("", parse), false);
  assert.equal(badNumber("  ", parse), false);
  assert.equal(badNumber("12,5", parse), false);
  assert.equal(badNumber("abc", parse), true);
  assert.equal(productProblem("", "", "", parse), "Typ angeben.");
  assert.equal(productProblem("LM24A", "x", "", parse), "Preis und Leistung als Zahl eingeben.");
  assert.equal(productProblem("LM24A", "", "1,5 VA", parse), "Preis und Leistung als Zahl eingeben.");
  assert.equal(productProblem("LM24A", "12,5", "3", parse), "");
  assert.equal(productProblem("LM24A", "", "", parse), "");
});

test("a product is saved with parsed numbers and a draft status when new", () => {
  const a = productToSave(product(), "12,5", "", true, parse);
  assert.equal(a.price, 12.5);
  assert.equal(a.va, null);
  assert.equal(a.status, "draft");
  assert.equal(productToSave(product(), "", "", false, parse).status, null);
  assert.equal(productToSave(product({ status: "released" }), "", "", true, parse).status, "released");
});

test("the product window says what happened", () => {
  assert.equal(savedMessage({ maker: "Belimo", typ: "LM24A" }, { created: true, version: 1, warnings: [] }), "Produkt Belimo LM24A angelegt (Stand 1).");
  assert.equal(savedMessage({ maker: "Belimo", typ: "LM24A" }, { created: false, version: 4, warnings: ["x", "y"] }), "Produkt Belimo LM24A gespeichert (Stand 4). Hinweis: x; y");
  assert.equal(productTitle(true, product()), "Neues Produkt");
  assert.equal(productTitle(false, product()), "Belimo LM24A");
  assert.match(productHint(true, product()), /^Die Kennung entsteht/);
  assert.equal(productHint(false, product({ id: "belimo-lm24a", version: 3 })), "Kennung belimo-lm24a, Stand 3. Jede Änderung steht im Änderungsprotokoll des Katalogs.");
  assert.equal(paramLabel({ label: "Nennweite", unit: "mm" }), "Nennweite (mm)");
  assert.equal(paramLabel({ label: "Typ" }), "Typ");
  const data = { a: "1" };
  assert.deepEqual(withData(data, "b", "2"), { a: "1", b: "2" });
  assert.deepEqual(data, { a: "1" });
});

test("the import counts only ticked new and changed rows", () => {
  assert.equal(isImportable("neu"), true);
  assert.equal(isImportable("geändert"), true);
  assert.equal(isImportable("unverändert"), false);
  assert.equal(isImportable("übersprungen"), false);
  assert.equal(importTotal(null, []), 0);
  assert.equal(importTotal(preview(), []), 13);
  assert.equal(importTotal(preview(), [2, 5]), 11);
  assert.deepEqual(toggleSkip([], 3), [3]);
  assert.deepEqual(toggleSkip([3, 5], 3), [5]);
});

test("the import preview gives its choices", () => {
  assert.deepEqual(columnMap(["maker", "", "typ"]), { 0: "maker", 1: "", 2: "typ" });
  assert.deepEqual(columnMap(undefined), {});
  assert.deepEqual(typeCodes([{ code: "AHU" }, { code: "VAV" }, { code: "AHU" }]), ["AHU", "VAV"]);
  assert.deepEqual(typeCodes(undefined), []);
  assert.equal(sampleValue(preview().sample, 0), "Belimo");
  assert.equal(sampleValue(preview().sample, 1), "x");
  assert.equal(sampleValue(preview().sample, 9), "");
  assert.equal(headerFromInput("3"), 2);
  assert.equal(headerFromInput("1"), 0);
  assert.equal(headerFromInput("0"), null);
  assert.equal(headerFromInput(""), null);
  assert.equal(headerFromInput("x"), null);
});

test("the import window says what it found and what it did", () => {
  assert.equal(importHint(null), "Datei wird gelesen …");
  assert.equal(importHint(preview()), "liste.xlsx: 2 neu, 1 geändert, 3 unverändert, 0 übersprungen. Leere Zellen löschen nie etwas.");
  assert.match(importHint(preview({ remembered: true })), /übersprungen, Spalten wie beim letzten Mal\./);
  assert.equal(importDoneMessage({ message: "3 neu.", failed: [] }), "3 neu.");
  assert.equal(importDoneMessage({ message: "3 neu.", failed: [["A1", "doppelt"], ["B2", "leer"], ["C3", "x"]] }), "3 neu. Nicht gespeichert: A1 (doppelt); B2 (leer)");
  assert.equal(importWaitText({ file: "C:\\x\\liste.csv" }), "liste.csv wird gelesen …");
  assert.equal(importWaitText(null), "Keine Datei gewählt.");
});
