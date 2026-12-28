// Logic of the ribbon (src/shell/ribbonLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { navigationIndex } from "../src/shell/navigation.ts";
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  activeTabId, compactCommands, ribbonCaption,
  barEntry,
  barMenuPosition,
  brief,
  dragStarted,
  entryIndex,
  groupsWatch,
  moveTargets,
  popPosition,
  selectionLabel,
  SELECTION_GROUPS,
  shortName,
  slotClass,
  tip,
  variantChecked,
  variantTag, releasesFocus,
} from "../src/shell/ribbonLogic.ts";

test("brief keeps the first clause and cuts long ones at a word", () => {
  assert.equal(brief(undefined), "");
  assert.equal(brief("Neues Schema aus einer Schemavorlage"), "Neues Schema aus einer Schemavorlage");
  assert.equal(brief("Blatt als DXF (R12, mm)"), "Blatt als DXF");
  assert.equal(brief("Wählen; Leitungen folgen"), "Wählen");
  assert.equal(brief("Erst – dann"), "Erst");
  const long = "Ein sehr langer Satz ohne Strichpunkt, der weit über die gut achtzig Zeichen hinausgeht und deshalb gekürzt wird";
  const cut = brief(long);
  assert.ok(cut.endsWith(" …"));
  assert.ok(cut.length <= 83);
  assert.ok(long.startsWith(cut.slice(0, -2)));
});

test("the tooltip has the name with its key and one short line", () => {
  assert.equal(tip({ label: "Speichern", keys: "Strg+S", desc: "Schema sichern (alle Blätter)" }), "Speichern (Strg+S)\nSchema sichern");
  assert.equal(tip({ label: "Leitung" }), "Leitung");
  assert.equal(tip({ label: "Rückgängig", keys: "Strg+Z", stage: "T4", desc: "egal" }), "Rückgängig (Strg+Z)\nNoch nicht verfügbar");
});

test("menus stay inside the window", () => {
  assert.deepEqual(popPosition({ bottom: 30, left: 100 }, 1000), { top: 32, left: 100 });
  assert.deepEqual(popPosition({ bottom: 30, left: 900 }, 1000), { top: 32, left: 740 });
  assert.deepEqual(barMenuPosition(100, 50, 1000), { top: 52, left: 100 });
  assert.deepEqual(barMenuPosition(990, 50, 1000), { top: 52, left: 760 });
});

test("a variant tag shows only for a variant other than the default", () => {
  assert.equal(shortName("Sicherung 3P"), "3P");
  assert.equal(shortName("Sicherung"), "");
  assert.equal(shortName("Schütz Spule"), "");
  assert.equal(variantTag(false, "b", "a", "Sicherung 3P"), "3P");
  assert.equal(variantTag(false, "a", "a", "Sicherung 3P"), "");
  assert.equal(variantTag(true, "b", "a", "Sicherung 3P"), "");
  assert.equal(variantChecked(false, "a", "a"), true);
  assert.equal(variantChecked(true, "a", "a"), false);
  assert.equal(variantChecked(false, "a", "b"), false);
});

test("bar keys name a standard part or a favourite", () => {
  assert.deepEqual(barEntry("p:fuse"), { kind: "part", id: "fuse" });
  assert.deepEqual(barEntry("f:FE-12"), { kind: "fav", id: "FE-12" });
});

test("slot classes mark the dragged entry and the drop position", () => {
  assert.equal(slotClass(null, "p:a", 0, 3), "sg-rslot");
  const drag = { key: "p:b", at: 1 };
  assert.equal(slotClass(drag, "p:a", 0, 3), "sg-rslot");
  assert.equal(slotClass(drag, "p:b", 1, 3), "sg-rslot is-dragged drop-before");
  assert.equal(slotClass({ key: "p:a", at: 3 }, "p:c", 2, 3), "sg-rslot drop-after");
  assert.equal(slotClass({ key: "p:a", at: 3 }, "p:b", 1, 3), "sg-rslot");
});

test("a drag starts after six pixels", () => {
  assert.equal(dragStarted(10, 10, 14, 14), false);
  assert.equal(dragStarted(10, 10, 10, 16), false);
  assert.equal(dragStarted(10, 10, 10, 17), true);
  assert.equal(dragStarted(0, 0, 3, 3, 4), true);
});

test("move targets are disabled at the ends and skip the entry itself to the right", () => {
  assert.deepEqual(moveTargets(0, 3), { leftOff: true, rightOff: false, left: -1, right: 2 });
  assert.deepEqual(moveTargets(1, 3), { leftOff: false, rightOff: false, left: 0, right: 3 });
  assert.deepEqual(moveTargets(2, 3), { leftOff: false, rightOff: true, left: 1, right: 4 });
  assert.equal(entryIndex(["p:a", "f:b"], "f:b"), 1);
  assert.equal(entryIndex(["p:a", "f:b"], null), -1);
});

test("the selection tab falls back to start and counts objects", () => {
  assert.equal(activeTabId("auswahl", false), "start");
  assert.equal(activeTabId("auswahl", true), "auswahl");
  assert.equal(activeTabId("einfuegen", false), "einfuegen");
  assert.equal(selectionLabel(1, 0), "1 Objekt");
  assert.equal(selectionLabel(4, 0), "4 Objekte");
  assert.equal(selectionLabel(4, 1), "1 Objekt");
  assert.equal(selectionLabel(1, 3), "3 Objekte");
});

test("the context groups are named and not empty", () => {
  assert.equal(groupsWatch(SELECTION_GROUPS), "Ändern,Gerät,Ordnen,Ausrichten");
  assert.ok(SELECTION_GROUPS.every((g) => g.items.length > 0));
});

test("a mouse click on a command gives the focus back to the sheet, a key press or a menu button keeps it", () => {
  assert.equal(releasesFocus(1, false), true);
  assert.equal(releasesFocus(2, false), true);
  assert.equal(releasesFocus(0, false), false);
  assert.equal(releasesFocus(1, true), false);
});


test("ribbon captions are local to the toolbar", () => {
  assert.equal(ribbonCaption("proj.data", "Projektinformationen"), "Projektdaten");
  assert.equal(ribbonCaption("file.save", "Speichern"), "Speichern");
  assert.equal(tip({ label: "Projektinformationen" }), "Projektinformationen");
});

test("keyboard navigation wraps in the current tab row or menu only", () => {
  assert.equal(navigationIndex("ArrowLeft", 0, 3, "horizontal"), 2);
  assert.equal(navigationIndex("ArrowRight", 2, 3, "horizontal"), 0);
  assert.equal(navigationIndex("ArrowDown", 2, 3, "horizontal"), null);
  assert.equal(navigationIndex("ArrowDown", -1, 3, "vertical"), 0);
  assert.equal(navigationIndex("ArrowUp", 0, 3, "vertical"), 2);
  assert.equal(navigationIndex("Home", 2, 3, "vertical"), 0);
  assert.equal(navigationIndex("End", 1, 3, "horizontal"), 2);
  assert.equal(navigationIndex("End", 0, 0, "horizontal"), null);
  assert.equal(navigationIndex("Escape", 1, 2, "vertical"), null);
});

test("compact groups keep stack order and refuse to hide nested actions", () => {
  const group = { label: "Data", compact: true, items: [{ stack: ["company", "people"] }, { stack: ["settings"] }] };
  assert.deepEqual(compactCommands(group, {}), ["company", "people", "-", "settings"]);
  assert.equal(compactCommands(group, { settings: ["details"] }), null);
  assert.equal(compactCommands({ ...group, items: [{ parts: "sps" }] }, {}), null);
  assert.equal(compactCommands({ ...group, compact: false }, {}), null);
});
