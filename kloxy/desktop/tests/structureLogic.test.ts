// Logic of the plant and sheet windows (src/plant/structureLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  changePlantReady,
  designation,
  existingPlants,
  groupLabel,
  groupRange,
  kindNote,
  levelsExample,
  newPlantReady,
  pageFormChanged,
  pageKindChanged,
  pagePropsHint,
  parseCount,
  plantForTrade,
  recentGoneMessage,
  recentTitle,
  sheetCountNote,
  titleRows,
  when,
  withPlaceParent,
  withPlantFunction,
  withPlantName,
} from "../src/plant/structureLogic.ts";
import type { GroupInfo, LevelsInfo, PageProps } from "../src/plant/ipc_structure.ts";

const group = (anl: string, ort: string, nums: number[]): GroupInfo => ({ anl, ort, name: "", pages: nums.map((num) => ({ num, title: `B${num}` })) });

const levels = (): LevelsInfo => ({
  plants: [
    { anl: "H12", name: "Heizung", function: "0100" },
    { anl: "L1", name: "Lueftung", function: "" },
  ],
  places: [
    { ort: "SGK01", parent: "B1.E2" },
    { ort: "SGK02", parent: "" },
  ],
  example: "",
});

const props = (o: Partial<PageProps> = {}): PageProps => ({ num: 3, title: "Speisung", anl: "H12", ort: "SGK01", idx: "A", kind: "auto", shown: "elektro", number: "3", format: "A3", is_project: true, plant_name: "", ...o });

test("page numbers and title rows come from typed text", () => {
  assert.equal(parseCount(" 12 "), 12);
  assert.ok(isNaN(parseCount("")));
  assert.ok(isNaN(parseCount("1a")));
  assert.ok(isNaN(parseCount("-3")));
  assert.deepEqual(titleRows("Speisung\n  Steuerung  \n\n"), ["Speisung", "Steuerung"]);
  assert.deepEqual(titleRows(""), []);
  assert.equal(sheetCountNote(1), "Ein Blatt je Zeile: 1 Blatt.");
  assert.equal(sheetCountNote(3), "Ein Blatt je Zeile: 3 Blätter.");
});

test("the plant letter follows the trade while the designation is short", () => {
  assert.equal(plantForTrade("H12", "L"), "L12");
  assert.equal(plantForTrade("", "L"), "L");
  assert.equal(plantForTrade("12", "K"), "K12");
  assert.equal(plantForTrade("HEIZ1", "L"), "HEIZ1");
});

test("the forms can be submitted only when complete", () => {
  const ok = { anl: "H12", first: 1, rows: ["a"], form: "f.ewd", isProject: true };
  assert.equal(newPlantReady(ok), true);
  assert.equal(newPlantReady({ ...ok, anl: "  " }), false);
  assert.equal(newPlantReady({ ...ok, first: NaN }), false);
  assert.equal(newPlantReady({ ...ok, rows: [] }), false);
  assert.equal(newPlantReady({ ...ok, form: "" }), false);
  assert.equal(newPlantReady({ ...ok, isProject: false }), false);
  assert.equal(changePlantReady(1, 5, true, false, true), true);
  assert.equal(changePlantReady(5, 1, true, false, true), false);
  assert.equal(changePlantReady(1, 5, false, false, true), false);
  assert.equal(changePlantReady(NaN, 5, true, true, true), false);
  assert.equal(changePlantReady(1, 5, false, true, false), false);
});

test("existing plants are listed with their sheet counts", () => {
  assert.equal(existingPlants([]), null);
  assert.equal(existingPlants([group("", "", [1, 2])]), null);
  assert.equal(existingPlants([group("H12", "SGK01", [1, 2]), group("L1", "", [3]), group("", "KG", [4])]), "Vorhanden: =H12 +SGK01 (2 Bl.), =L1 (1 Bl.),  +KG (1 Bl.)");
});

test("a group gives its sheet range", () => {
  const g = group("H12", "SGK01", [4, 2, 7]);
  assert.deepEqual(groupRange(g), { from: 2, to: 7 });
  assert.equal(groupLabel(group("H12", "SGK01", [4, 5, 6])), "=H12 +SGK01, Blatt 4–6");
  assert.equal(groupLabel(group("", "", [1])), "ohne Anlage, Blatt 1–1");
});

test("the designation example follows the levels", () => {
  assert.equal(designation("H12", "SGK01", "0100", "B1.E2"), "==0100=H12++B1.E2+SGK01-K1");
  assert.equal(designation("=H12", "", "", ""), "=H12-K1");
  assert.equal(designation(" ", "+SGK01+", "", ""), "+SGK01-K1");
  assert.equal(levelsExample(null), "");
  assert.equal(levelsExample({ plants: [], places: [], example: "" }), "");
  assert.equal(levelsExample(levels()), "==0100=H12++B1.E2+SGK01-K1");
});

test("editing one row of the levels leaves the rest alone", () => {
  const lv = levels();
  const a = withPlantName(lv, 1, "Lüftung Nord");
  assert.equal(a.plants[1].name, "Lüftung Nord");
  assert.equal(a.plants[0].name, "Heizung");
  assert.equal(lv.plants[1].name, "Lueftung");
  assert.equal(a.places, lv.places);
  assert.equal(withPlantFunction(lv, 1, "0200").plants[1].function, "0200");
  assert.equal(withPlantFunction(lv, 1, "0200").plants[0].function, "0100");
  assert.equal(withPlaceParent(lv, 1, "B2").places[1].parent, "B2");
  assert.equal(withPlaceParent(lv, 1, "B2").places[0].parent, "B1.E2");
  assert.equal(withPlaceParent(lv, 1, "B2").plants, lv.plants);
});

test("the sheet properties know what changed", () => {
  const p = props();
  const same = { title: "Speisung", anl: "H12", ort: "SGK01", idx: "A" };
  assert.equal(pageFormChanged(p, same), false);
  assert.equal(pageFormChanged(p, { ...same, idx: "B" }), true);
  assert.equal(pageFormChanged(p, { ...same, title: "Neu" }), true);
  assert.equal(pageFormChanged(null, { ...same, title: "Neu" }), false);
  assert.equal(pageKindChanged(p, "auto"), false);
  assert.equal(pageKindChanged(p, "prinzip"), true);
  assert.equal(pageKindChanged(null, "prinzip"), false);
});

test("the sheet properties explain themselves", () => {
  assert.equal(pagePropsHint(props({ plant_name: "Heizgruppe" })), "Anlage =H12: Heizgruppe");
  assert.equal(pagePropsHint(props({ is_project: false })), "Einzeldokument: Anlage, Ort und Index gibt es nur in Projekten.");
  assert.equal(pagePropsHint(props()), "Ändert sich Anlage oder Ort, folgen die Kennzeichen der Geräte auf dem Blatt.");
  assert.equal(pagePropsHint(null), "Ändert sich Anlage oder Ort, folgen die Kennzeichen der Geräte auf dem Blatt.");
  assert.equal(kindNote("auto", "prinzip"), "Wird erkannt: Prinzipschema.");
  assert.equal(kindNote("auto", "liste"), "Wird erkannt: Listenblatt.");
  assert.equal(kindNote("auto", "elektro"), "Wird erkannt: Stromlaufplan.");
  assert.equal(kindNote("elektro", "prinzip"), "Gewählt");
});

test("recent projects show a date and a missing folder", () => {
  assert.equal(when(0), "");
  assert.equal(when(Date.UTC(2026, 11, 9, 12) / 1000), "09.12.2026");
  assert.equal(recentTitle({ path: "C:/p", exists: true }), "C:/p");
  assert.equal(recentTitle({ path: "C:/p", exists: false }), "C:/p\nDen Ordner gibt es nicht mehr.");
  assert.equal(recentGoneMessage({ name: "Halle" }), "Halle: den Ordner gibt es nicht mehr.");
});
