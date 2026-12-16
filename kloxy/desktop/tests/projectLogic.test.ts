// Logic of the project windows (src/project/projectLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  companyHint,
  sheetRule,
  withSheetRule,
  dataHint,
  dataRows,
  effectivePattern,
  exampleTag,
  fileLabel,
  isPathMode,
  labelsOk,
  missingCsvName,
  modePattern,
  needsTarget,
  newAttribute,
  parseLogoSize,
  parseMaxPages,
  removeAt,
  replaceAt,
  settingsChanges,
  tableLabel,
  tagMode,
  targetFrom,
  targetKey,
  textRows,
  toggleOption,
  translatedPdfName,
  withMode,
  type AttrRow,
} from "../src/project/projectLogic.ts";
import type { Attribute, FieldChoice, ProjectData, ProjectSettings } from "../src/project/ipc.ts";

const same = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 0.5);
const field = (x: number, label = "F"): FieldChoice => ({ rect: [x, 0, 10, 10], label, text: "", describe: `Feld ${x}` });
const attr = (label: string, target: Attribute["target"] = "None"): Attribute => ({ label, value: "v", target });
const row = (label: string, target: Attribute["target"] = "None"): AttrRow => ({ a: attr(label, target), text: "" });

test("target key and back", () => {
  const fields = [field(0, "A"), field(50, "B")];
  assert.equal(targetKey("None", fields, same), "none");
  assert.equal(targetKey({ Header: 2 }, fields, same), "h2");
  assert.equal(targetKey({ Field: { rect: [50.2, 0, 10, 10], label: "B" } }, fields, same), "f1");
  assert.equal(targetKey({ Field: { rect: [99, 0, 10, 10], label: "X" } }, fields, same), "cur");
  const r = row("x", { Field: { rect: [99, 0, 10, 10], label: "X" } });
  assert.equal(targetFrom("none", r, fields), "None");
  assert.equal(targetFrom("cur", r, fields), r.a.target);
  assert.deepEqual(targetFrom("h3", r, fields), { Header: 3 });
  assert.deepEqual(targetFrom("f1", r, fields), { Field: { rect: fields[1].rect, label: "B" } });
});

test("labels must be filled and unique", () => {
  assert.equal(labelsOk([row("A"), row("B")]), "");
  assert.equal(labelsOk([]), "");
  assert.equal(labelsOk([row("A"), row("  ")]), "Jedes Attribut braucht eine Bezeichnung.");
  assert.equal(labelsOk([row("A"), row(" a ")]), "Zwei Attribute haben dieselbe Bezeichnung.");
});

test("attribute rows and list edits", () => {
  assert.deepEqual(newAttribute(), { label: "", value: "", target: "None" });
  const d = { attributes: [attr("A"), attr("B")], target_texts: ["Titel"] } as unknown as ProjectData;
  assert.deepEqual(dataRows(d).map((r) => r.text), ["Titel", ""]);
  assert.deepEqual(textRows([attr("A")]).map((r) => r.text), [""]);
  assert.deepEqual(replaceAt([1, 2, 3], 1, 9), [1, 9, 3]);
  assert.deepEqual(removeAt([1, 2, 3], 0), [2, 3]);
});

test("hints prefer the last message", () => {
  const d = { saved: true, sidecar: "x.json" } as unknown as ProjectData;
  assert.equal(dataHint("ok", d), "ok");
  assert.equal(dataHint("", d), "Gespeichert in x.json");
  assert.equal(dataHint("", { ...d, sidecar: null }), "Im Projekt gespeichert");
  assert.equal(dataHint("", { ...d, saved: false }), "Noch nicht gespeichert: es gelten die Vorgaben aus dem Schema.");
  assert.equal(dataHint("", null), undefined);
  assert.equal(companyHint("ok", false), "ok");
  assert.equal(companyHint("", false), "Im Ordner liegt noch kein Profil: es gelten die Vorgaben, gespeichert wird beim ersten Speichern.");
  assert.equal(companyHint("", true), undefined);
  assert.equal(companyHint("", undefined), undefined);
});

test("logo size accepts a decimal comma and ignores text", () => {
  assert.equal(parseLogoSize("12,5"), 12.5);
  assert.equal(parseLogoSize("8"), 8);
  assert.equal(parseLogoSize("x"), null);
  assert.equal(parseLogoSize(""), null);
});

test("translate helpers", () => {
  assert.equal(needsTarget("fehlend"), true);
  assert.equal(needsTarget("pdf"), true);
  assert.equal(needsTarget("ersetzen"), false);
  assert.equal(tableLabel({ language: "Französisch", id: "fr", entries: 120, path: "p" } as never), "Französisch (fr, 120 Einträge)");
  assert.equal(fileLabel("C:\\a\\Texte_fr.txt"), "Texte_fr.txt");
  assert.equal(fileLabel("/a/b.txt"), "b.txt");
  assert.equal(missingCsvName("fr"), "Fehlende_Texte_fr.csv");
  assert.equal(translatedPdfName("Anlage.PDF", "fr"), "Anlage_fr.pdf");
  assert.equal(translatedPdfName("Anlage", "fr"), "Anlage");
});

test("tag modes and patterns", () => {
  assert.equal(tagMode("bks_x"), "bks");
  assert.equal(tagMode(""), "");
  assert.equal(isPathMode("kbs"), true);
  assert.equal(isPathMode("man"), false);
  assert.equal(modePattern("kbs"), "{bk}{blatt}{pfad}");
  assert.equal(modePattern("bks"), "{blatt}{bk}{pfad}");
  assert.equal(withMode("bks_a_b", "kbs"), "kbs_a_b");
  assert.equal(withMode("man", "bks"), "bks");
  assert.equal(effectivePattern("  ", "kbs"), "{bk}{blatt}{pfad}");
  assert.equal(effectivePattern(" {bk}{pfad} ", "kbs"), "{bk}{pfad}");
  assert.equal(exampleTag("{blatt}{bk}{pfad}", "M", 101, 2), "-101M2");
  assert.equal(exampleTag("{bk}{blatt}{pfad}", "W", 290, 5), "-W2905");
});

test("max pages and options", () => {
  assert.equal(parseMaxPages("120", 5), 120);
  assert.equal(parseMaxPages("", 5), 0);
  assert.equal(parseMaxPages("12a", 5), 5);
  assert.deepEqual(toggleOption(["a"], "b", true), ["a", "b"]);
  assert.deepEqual(toggleOption(["a", "b"], "a", false), ["b"]);
});

const settings = (over: Partial<ProjectSettings> = {}): ProjectSettings => ({
  is_project: true,
  created: "",
  modified: "",
  header: ["", "", ""],
  norm: "DIN",
  tag_format: "bks",
  tag_mode: "bks",
  tag_prefix: false,
  tag_upper: false,
  tag_per_anl: false,
  max_pages: 100,
  options: ["snap"],
  option_words: ["snap", "grid"],
  hide: "",
  logo: "",
  tag_profile: "std",
  tag_profiles: [],
  tag_pattern: "",
  tag_reorder: false,
  tag_split_strips: false,
  tag_cables_serial: false,
  ...over,
});

test("settings changes list only what differs", () => {
  const s = settings();
  assert.deepEqual(settingsChanges(s, s), []);
  assert.deepEqual(settingsChanges(null, s), []);
  assert.deepEqual(settingsChanges(s, null), []);
  assert.deepEqual(settingsChanges(s, settings({ norm: "IEC", max_pages: 200, options: ["snap", "grid"], hide: "x", tag_profile: "p" })), [
    ["norm", "IEC"],
    ["blattzahl", "200"],
    ["optionen", "snap grid"],
    ["hide", "x"],
    ["profil", "p"],
  ]);
  assert.deepEqual(settingsChanges(s, settings({ tag_format: "kbs", tag_pattern: " {bk} ", tag_reorder: true, tag_split_strips: true, tag_cables_serial: true })), [
    ["kennzeichen", "kbs"],
    ["muster", "{bk}"],
    ["index", "neu"],
    ["leisten", "aufteilen"],
    ["kabel", "fortlaufend"],
  ]);
  assert.deepEqual(settingsChanges(settings({ tag_reorder: true }), settings()), [["index", "stabil"]]);
});

test("a sheet type keeps only a rule that says something", () => {
  const rules = withSheetRule([], { sheet: "terminal_plan", form: "Klemmen.ewp", dcc: "" });
  assert.deepEqual(sheetRule(rules, "terminal_plan"), { sheet: "terminal_plan", form: "Klemmen.ewp", dcc: "" });
  assert.deepEqual(sheetRule(rules, "cover"), { sheet: "cover", form: null, dcc: "" });
  const changed = withSheetRule(rules, { sheet: "terminal_plan", form: "Klemmen.ewp", dcc: "EMA" });
  assert.equal(changed.length, 1);
  assert.equal(changed[0].dcc, "EMA");
  assert.deepEqual(withSheetRule(changed, { sheet: "terminal_plan", form: null, dcc: " " }), []);
});
