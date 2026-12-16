// Logic of the company standard in the settings window (src/settings/standardLogic.ts) and the way the window counts its
// parts. Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import type { Extra } from "../src/settings/windowLogic.ts";
import type { SettingDef, StandardDifference, StandardOverview, StandardStatus } from "../src/settings/ipc.ts";

register("./tsResolve.mjs", import.meta.url);
const L = await import("../src/settings/standardLogic.ts");
const { firstPage, pageLayout, searchHits, shown, treeOf } = await import("../src/settings/windowLogic.ts");

const registry: SettingDef[] = JSON.parse(readFileSync(new URL("../src-tauri/testdata/registry.json", import.meta.url), "utf8"));
const def = (key: string): SettingDef => {
  const d = registry.find((x) => x.key === key);
  assert.ok(d, key);
  return d;
};

const status = (extra: Partial<StandardStatus> = {}): StandardStatus => ({ project: true, exists: true, version: 7, followed: 5, declined: null, newer: true, offered: true, text: "Firmenstandard 7 verfügbar (Projekt folgt 5)", error: null, ...extra });
const diff = (extra: Partial<StandardDifference> = {}): StandardDifference => ({ key: "standard.tag_profile", label: "Kennzeichnung", area: "standards", kind: "value", old: "81346-2009", new: "81346-2020", project: null, overridden: false, masked: false, touches: null, effect: null, ...extra });

test("a change of the log reads old to new, and a lock or a file in one word", () => {
  const profile = def("standard.tag_profile");
  assert.equal(L.changeText({ key: profile.key, kind: "value", old: "a", new: "b" }, registry), `${profile.label}: a → b`);
  assert.equal(L.changeText({ key: profile.key, kind: "value", old: null, new: true }, registry), `${profile.label}: Vorgabe → ein`);
  assert.equal(L.changeText({ key: profile.key, kind: "lock", new: true }, registry), `${profile.label}: festgelegt`);
  assert.equal(L.changeText({ key: profile.key, kind: "lock", old: true, new: false }, registry), `${profile.label}: freigegeben`);
  assert.equal(L.changeText({ key: "Formulare/A3.ewp", kind: "file", new: "ab12" }, registry), "Formulare/A3.ewp: neu");
  assert.equal(L.changeText({ key: "Formulare/A3.ewp", kind: "file", old: "ab12", new: "cd34" }, registry), "Formulare/A3.ewp: geändert");
  assert.equal(L.changeText({ key: "pipeline.json", kind: "file", old: "ab12" }, registry), "pipeline.json: entfernt");
  assert.equal(L.changeText({ key: "unknown.key", kind: "value", old: 1.5, new: 2 }, registry), "unknown.key: 1,5 → 2", "a key the registry does not know is shown as it is");
  assert.equal(L.valueText(["a", "b"]), "2 Einträge");
  assert.equal(L.valueText(""), "leer");
});

test("the log shows version, person and date, newest first as the core sends it", () => {
  const log = [
    { version: 7, date: "2026-12-14", note: "Kennzeichnung", author: "A. Muster", changes: [{ key: "standard.tag_profile", kind: "value" as const, old: "x", new: "y" }] },
    { version: 6, date: "2026-12-13", note: "Datei Formulare/A3.ewp: geändert" },
  ];
  const rows = L.logRows(log);
  assert.deepEqual(rows.map((r) => [r.title, r.who, r.changes]), [["Version 7", "A. Muster", 1], ["Version 6", "", 0]]);
  assert.equal(L.changeLines(log[0], registry).length, 1);
  assert.deepEqual(L.changeLines(undefined, registry), []);
  const o: StandardOverview = { dir: "C:/Firma", exists: true, version: 7, name: "Muster AG", log, manager: true, author: "A. Muster" };
  assert.equal(L.overviewLine(o), "Firmenstandard 7, Muster AG");
  assert.equal(L.overviewLine({ ...o, exists: false, version: 0 }), "Der Firmenordner hat noch keinen Standard");
  assert.equal(L.authorLine(o), "Änderungen erscheinen unter A. Muster");
  assert.match(L.authorLine({ ...o, author: "unbekannt" }), /ohne Namen/);
});

test("the project block says which version it follows and offers only what is possible", () => {
  assert.equal(L.followLine(status()), "Firmenstandard 7 verfügbar (Projekt folgt 5)");
  assert.equal(L.followLine(status({ newer: false, offered: false, text: "" })), "Das Projekt folgt dem Firmenstandard 5");
  assert.equal(L.followLine(status({ followed: null, newer: false, offered: false, text: "" })), "Firmenstandard 7");
  assert.equal(L.followLine(status({ project: false })), "Kein Projekt geöffnet");
  assert.equal(L.followLine(status({ exists: false })), "Die Firma hat noch keinen Standard");
  assert.equal(L.followLine(status({ error: "Der Firmenstandard ist nicht lesbar" })), "Der Firmenstandard ist nicht lesbar");
  assert.deepEqual(L.followActions(status()), { review: true, keep: true, hold: false });
  assert.deepEqual(L.followActions(status({ offered: false, declined: 7 })), { review: true, keep: false, hold: false }, "a declined version can still be looked at");
  assert.deepEqual(L.followActions(status({ followed: null, newer: false, offered: false })), { review: false, keep: false, hold: true });
  assert.deepEqual(L.followActions(status({ project: false })), { review: false, keep: false, hold: false });
  assert.equal(L.footerNotice(status()), "Firmenstandard 7 verfügbar (Projekt folgt 5)");
  assert.equal(L.footerNotice(status({ offered: false })), "");
  assert.equal(L.footerNotice(null), "");
});

test("the differences name what the project keeps and what the company fixed", () => {
  const items = [diff(), diff({ key: "standard.pin_grid", label: "Pinraster", old: 5, new: 2.5, overridden: true, project: 5 }), diff({ key: "tags.pattern", label: "Muster", masked: true }), diff({ key: "Formulare/A3.ewp", label: "", kind: "file", old: "ab", new: "cd" }), diff({ key: "checks.tags", label: "Kennzeichen prüfen", kind: "lock", old: false, new: true })];
  const rows = L.diffRows(items);
  assert.deepEqual(rows.map((r) => r.text), ["81346-2009 → 81346-2020", "5 → 2,5", "81346-2009 → 81346-2020", "geändert", "festgelegt"]);
  assert.deepEqual(rows.map((r) => r.flag), ["", "Projekt überschreibt", "Von der Firma festgelegt", "", ""]);
  assert.equal(rows[3].label, "A3.ewp", "a file is named by its file name");
  assert.equal(L.overridden(items), 1, "a value the company fixed is not one the project keeps");
  assert.equal(L.updateHeadline(status(), 5), "Von Version 5 zu Version 7: 5 Unterschiede");
  assert.equal(L.updateHeadline(status({ followed: null }), 1), "Von keiner Version zu Version 7: 1 Unterschied");
});

test("what the version does to the sheets is told before it is taken", () => {
  const effect = { touches: "letters" as const, noun: ["Kennzeichen", "Kennzeichen"] as [string, string], count: 12, sheets: [101], items: [] };
  const touching = diff({ touches: "letters", effect });
  assert.equal(L.touchedCount([touching]), 12);
  assert.equal(L.touchedCount([{ ...touching, overridden: true }]), 0, "a value the project set itself does not rename anything");
  assert.equal(L.updateDetail([touching, diff({ overridden: true })]), "12 Kennzeichen würden umbenannt, 1 eigener Wert des Projekts bleibt");
  assert.equal(L.updateDetail([diff()]), "");
  assert.deepEqual(L.UPDATE_ACTIONS.map((a) => a.existing), ["keep", "follow"]);
});

test("the assistant starts with the Swiss defaults and says what is missing", () => {
  const f = L.emptySetup();
  assert.deepEqual([f.letters, f.colours, f.paper], ["iec2009", "ch", "a3_landscape"]);
  assert.equal(L.setupProblem(f), "Der Firmenname fehlt");
  assert.equal(L.setupProblem({ ...f, name: "Muster AG" }), "Der Name der Person, die den Standard pflegt, fehlt");
  assert.equal(L.setupProblem({ ...f, name: "Muster AG", manager: "A. Muster" }), "Der Ordner fehlt");
  const ready = { ...f, name: " Muster AG ", manager: "A. Muster", dir: "C:/Firmen/Muster", logo: "  " };
  assert.equal(L.setupProblem(ready), "");
  assert.deepEqual(L.setupSpec(ready), { dir: "C:/Firmen/Muster", name: "Muster AG", address: "", logo: null, manager: "A. Muster", letters: "iec2009", colours: "ch", paper: "a3_landscape" });
  assert.deepEqual(L.LETTERS.map((x) => x.id), ["iec2009", "iec2020", "din40719"]);
  assert.deepEqual(L.COLOURS.map((x) => x.id), ["ch", "en60204"]);
  assert.deepEqual(L.PAPERS.map((x) => x.id), ["a3_landscape", "a4_portrait"]);
  const created = { dir: "C:/Firmen/Muster", version: 1, forms: ["a", "b"], templates: ["c"], lists: ["d", "e", "f"] };
  assert.equal(L.createdLine(created), "Firma eingerichtet: 2 Formulare, 1 Vorlagen, 3 Listen");
  assert.deepEqual(L.setupPatch(created), { paths: { company_dir: "C:/Firmen/Muster" } });
});

test("the folder of a company is its name below the folder that was chosen", () => {
  assert.equal(L.folderName('Muster: "Haustechnik" AG.'), "Muster Haustechnik AG");
  assert.equal(L.suggestedDir("C:\\Firmen\\", "Muster AG"), "C:\\Firmen\\Muster AG");
  assert.equal(L.suggestedDir("/home/firmen", "Muster AG"), "/home/firmen/Muster AG");
  assert.equal(L.suggestedDir("C:\\Firmen", ""), "C:\\Firmen", "without a name the chosen folder stays");
});

test("a project sees the company as the version it follows, not as the folder is now", () => {
  const d = def("standard.tag_profile");
  const project = { ...d, company: "81346-2020", followed: "81346-2009", project: "81346-2009", value: "81346-2009" };
  const s = shown(project, "project");
  assert.equal(s.inherited, "81346-2009");
  assert.equal(s.deviates, false, "the project has the value of the version it follows");
  assert.equal(shown({ ...project, followed: null }, "project").inherited, d.default, "a version that left the value to the program");
  const old = { ...project } as Partial<SettingDef>;
  delete old.followed;
  assert.equal(shown(old as SettingDef, "project").inherited, "81346-2020", "without a version the live company is what counts");
});

test("the standard blocks open the page Allgemein under both roots and are found by the search", () => {
  const extras: Extra[] = [
    { id: "extra.standard_admin", area: "general", scope: "company", label: "Firmenstandard: Version und Änderungsprotokoll", synonyms: ["Version", "Protokoll"], section: "" },
    { id: "extra.standard_follow", area: "general", scope: "project", label: "Firmenstandard des Projekts", synonyms: ["Unterschiede", "Aktualisieren"], section: "Firmenstandard", first: true },
  ];
  const tree = treeOf(registry, extras);
  const general = (scope: "company" | "project") => tree.find((r) => r.scope === scope)!.pages.find((p) => p.area === "general");
  assert.ok(general("company") && general("project"));
  assert.equal(firstPage(tree, "project")!.area, "general", "the project opens on what it follows");
  const page = pageLayout(registry, extras, { scope: "project", area: "general", label: "Allgemein" });
  assert.equal(page[0].items[0].kind === "extra" && page[0].items[0].extra.id, "extra.standard_follow", "the block comes first");
  const hits = searchHits(registry, extras, "unterschiede");
  assert.ok(hits.some((h) => h.id === "extra.standard_follow" && h.scopes[0] === "project"), "the project block is found by its own words");
  assert.ok(searchHits(registry, extras, "protokoll").some((h) => h.id === "extra.standard_admin"));
});

test("who changes the standard is the person signed in, no setting of the registry", () => {
  for (const key of ["paths.manager_name", "paths.standard_manager", "paths.catalog_manager"]) assert.ok(!registry.some((d) => d.key === key), key);
});
