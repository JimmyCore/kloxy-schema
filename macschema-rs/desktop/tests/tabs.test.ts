// Tab-Modell der Blatt-Tabs (src/sheet/tabs.ts). Lauf: `node --test "tests/*.test.ts"` im Ordner desktop (check.ps1).

import { test } from "node:test";
import assert from "node:assert/strict";
import { ALL_ID, activateTab, closeTab, initialTabs, loadTabs, openTab, pruneTabs, retargetTab, saveTabs, stepTab } from "../src/sheet/tabs.ts";

const pages = (s: ReturnType<typeof initialTabs>) => s.tabs.map((t) => t.page);
const activePage = (s: ReturnType<typeof initialTabs>) => s.tabs.find((t) => t.id === s.active)?.page;
const idOf = (s: ReturnType<typeof initialTabs>, page: number) => s.tabs.find((t) => t.page === page)!.id;

test("Kennungen bleiben eindeutig, auch nach einem Wechsel des Blatts", () => {
  let s = openTab(openTab(initialTabs(), 1), 2);
  s = retargetTab(s, idOf(s, 1), 5);
  s = openTab(s, 1);
  assert.equal(new Set(s.tabs.map((t) => t.id)).size, s.tabs.length);
});

test("öffnen: neben dem aktiven, aktiv; doppelt öffnen macht nur aktiv", () => {
  let s = openTab(initialTabs(), 210);
  s = openTab(s, 101);
  assert.deepEqual(pages(s), [null, 210, 101]);
  s = activateTab(s, ALL_ID);
  s = openTab(s, 5);
  assert.deepEqual(pages(s), [null, 5, 210, 101], "neben dem aktiven Tab");
  s = openTab(s, 210);
  assert.deepEqual(pages(s), [null, 5, 210, 101], "kein zweiter Tab");
  assert.equal(activePage(s), 210);
});

test("schliessen: Nachbar wird aktiv, «alle Blätter» bleibt", () => {
  let s = openTab(openTab(openTab(initialTabs(), 1), 2), 3);
  s = activateTab(s, idOf(s, 2));
  s = closeTab(s, idOf(s, 2));
  assert.deepEqual(pages(s), [null, 1, 3]);
  assert.equal(activePage(s), 3, "rechter Nachbar");
  s = closeTab(s, idOf(s, 3));
  assert.equal(activePage(s), 1, "sonst linker");
  assert.deepEqual(closeTab(s, ALL_ID), s, "alle Blätter bleibt");
  s = activateTab(s, ALL_ID);
  s = closeTab(s, idOf(s, 1));
  assert.equal(s.active, ALL_ID, "ein anderer Tab bleibt aktiv");
});

test("weiterschalten im Kreis", () => {
  let s = openTab(openTab(initialTabs(), 1), 2);
  s = stepTab(s, 1);
  assert.equal(s.active, ALL_ID);
  s = stepTab(s, -1);
  assert.equal(activePage(s), 2);
});

test("Blatt-Tab springt auf ein anderes Blatt; hatte ein anderer Tab es, geht der zu", () => {
  let s = openTab(openTab(initialTabs(), 1), 2);
  const id = idOf(s, 2);
  s = retargetTab(s, id, 7);
  assert.deepEqual(pages(s), [null, 1, 7]);
  assert.equal(activePage(s), 7);
  assert.equal(idOf(s, 7), id, "derselbe Tab, dieselbe Ansicht");
  s = retargetTab(s, idOf(s, 7), 1);
  assert.deepEqual(pages(s), [null, 1]);
  assert.equal(activePage(s), 1);
  assert.deepEqual(retargetTab(s, ALL_ID, 3), s, "alle Blätter wechselt nie");
});

test("Abgleich mit der Blattliste", () => {
  let s = openTab(openTab(initialTabs(), 1), 2);
  s = pruneTabs(s, [1, 3]);
  assert.deepEqual(pages(s), [null, 1]);
  assert.equal(s.active, ALL_ID, "aktiver Tab war weg");
  assert.equal(pruneTabs(s, [1]), s, "nichts zu tun: derselbe Zustand");
});

test("speichern und laden je Projekt", () => {
  let s = openTab(openTab(openTab(initialTabs(), 4), 9), 2);
  s = activateTab(s, idOf(s, 9));
  const saved = JSON.parse(JSON.stringify(saveTabs(s)));
  assert.deepEqual(saved, { pages: [4, 9, 2], active: 9 });
  const back = loadTabs(saved, [2, 4, 9]);
  assert.deepEqual(pages(back), [null, 4, 9, 2]);
  assert.equal(activePage(back), 9);
  const fewer = loadTabs(saved, [2, 4]);
  assert.deepEqual(pages(fewer), [null, 4, 2]);
  assert.equal(fewer.active, ALL_ID);
  assert.deepEqual(loadTabs(null, [1]), initialTabs());
  assert.deepEqual(loadTabs({ pages: "x" }, [1]), initialTabs());
});
