// Logic of the context menu (src/shell/contextMenuLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { menuAction, menuRows, parts, stepCursor, usableIndexes, usableSubIndexes } from "../src/shell/contextMenuLogic.ts";
import type { MenuItem } from "../src/settings/ipc.ts";

const item = (cmd: string, arg: string | null = null, o: Partial<MenuItem> = {}): MenuItem => ({ kind: "item", label: cmd, cmd, arg, keys: "", enabled: true, items: [], prompt: null, ...o });

test("parts reads page, x and y", () => {
  assert.deepEqual(parts("3,10.5,-2"), [3, 10.5, -2]);
  assert.deepEqual(parts(null), [NaN]);
});

test("an entry with a question asks first", () => {
  const prompt = { title: "AKS ändern", label: "AKS", key: "aks", value: "A1", action: "Ändern" };
  const a = menuAction(item("obj.aks", "7", { prompt }));
  assert.deepEqual(a, { kind: "prompt", prompt });
});

test("UI entries are told apart", () => {
  assert.deepEqual(menuAction(item("ui.local", "2")), { kind: "local", index: 2 });
  assert.deepEqual(menuAction(item("ui.symedit", "ETK001|Firma")), { kind: "symedit", id: "ETK001", lib: "Firma" });
  assert.deepEqual(menuAction(item("ui.symedit", "ETK001")), { kind: "symedit", id: "ETK001", lib: "" });
  assert.deepEqual(menuAction(item("ui.symsave")), { kind: "symsave" });
  assert.deepEqual(menuAction(item("ui.tab", "4")), { kind: "tab", page: 4 });
  assert.deepEqual(menuAction(item("ui.tabwin", "5")), { kind: "tabwin", page: 5 });
  assert.deepEqual(menuAction(item("ui.typical", "1,20,30")), { kind: "ui", cmd: "ui.typical", page: 1, x: 20, y: 30 });
  assert.deepEqual(menuAction(item("ui.unknown", "1,2,3")), { kind: "ui", cmd: "ui.unknown", page: 1, x: 2, y: 3 });
});

test("other entries are a core command with argument or a command of the registry", () => {
  assert.deepEqual(menuAction(item("edit.rotate", "90")), { kind: "kernel", cmd: "edit.rotate", arg: "90" });
  assert.deepEqual(menuAction(item("edit.delete")), { kind: "command", cmd: "edit.delete" });
  assert.deepEqual(menuAction(item("edit.copy", "")), { kind: "kernel", cmd: "edit.copy", arg: "" });
});

test("the cursor stops at enabled entries and submenus only", () => {
  const items = [item("a"), { ...item("sep"), kind: "sep" as const }, item("b", null, { enabled: false }), item("c", null, { kind: "sub" }), { ...item("n"), kind: "note" as const }];
  assert.deepEqual(usableIndexes(items), [0, 3]);
  assert.deepEqual(usableSubIndexes(items), [0]);
});

test("stepCursor wraps around and starts at the ends", () => {
  const list = [0, 3, 5];
  assert.equal(stepCursor(list, -1, 1), 0);
  assert.equal(stepCursor(list, -1, -1), 5);
  assert.equal(stepCursor(list, 0, 1), 3);
  assert.equal(stepCursor(list, 5, 1), 0);
  assert.equal(stepCursor(list, 0, -1), 5);
  assert.equal(stepCursor(list, 2, 1), 0);
});

test("PLC card groups expose selectable channels with their own station and slot", () => {
  const first = item("plc.link", "station=S1;steckplatz=1;kanal=AI0", { label: "AI0" });
  const second = item("plc.link", "station=S2;steckplatz=2;kanal=AI0", { label: "AI0" });
  const cards = [
    item("A", null, { kind: "sub", items: [first, { ...first, enabled: false }] }),
    item("B", null, { kind: "sub", items: [second] }),
    item("C", null, { kind: "sub", items: [first], enabled: false }),
  ];
  const [menu] = menuRows([item("Kanal", null, { kind: "sub", items: cards })]);
  assert.deepEqual(menu.items.map(i => i.kind), ["note", "item", "item", "note", "item", "note", "item"]);
  assert.deepEqual(usableSubIndexes(menu.items), [1, 4]);
  assert.deepEqual(menuAction(menu.items[4]), { kind: "kernel", cmd: "plc.link", arg: second.arg });
  assert.equal(cards[2].items[0].enabled, true);
});
