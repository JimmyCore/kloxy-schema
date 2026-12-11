// Tab-Modell der Blatt-Tabs (src/sheet/tabs.ts). Lauf: `node --test "tests/*.test.ts"` im Ordner desktop (cargo xtask check).

import { test } from "node:test";
import assert from "node:assert/strict";
import { ALL_ID, activateTab, attachTab, closeTab, detachTab, docked, duplicateTab, initialTabs, isAll, loadTabs, moveTab, openListTab, openTab, pruneTabs, retargetTab, saveTabs, setTabRect, stepTab } from "../src/sheet/tabs.ts";

const pages = (s: ReturnType<typeof initialTabs>) => s.tabs.map((t) => t.page);
const activePage = (s: ReturnType<typeof initialTabs>) => s.tabs.find((t) => t.id === s.active)?.page;
const idOf = (s: ReturnType<typeof initialTabs>, page: number) => s.tabs.find((t) => t.page === page)!.id;

test("Kennungen bleiben eindeutig, auch nach einem Wechsel des Blatts", () => {
  let s = openTab(openTab(initialTabs(), 1), 2);
  s = retargetTab(s, idOf(s, 1), 5);
  s = openTab(s, 1);
  assert.equal(new Set(s.tabs.map((t) => t.id)).size, s.tabs.length);
});

test("öffnen: neben dem aktiven, aktiv; ein Blatt darf zweimal offen sein", () => {
  let s = openTab(initialTabs(), 210);
  s = openTab(s, 101);
  assert.deepEqual(pages(s), [null, 210, 101]);
  s = activateTab(s, ALL_ID);
  s = openTab(s, 5);
  assert.deepEqual(pages(s), [null, 5, 210, 101], "neben dem aktiven Tab");
  s = openTab(s, 210);
  assert.deepEqual(pages(s), [null, 5, 210, 210, 101], "zweiter Tab mit demselben Blatt");
  assert.equal(s.active, s.tabs[2].id);
  const first = s.tabs[3].id;
  s = duplicateTab(s, first);
  assert.deepEqual(pages(s), [null, 5, 210, 210, 210, 101], "duplizieren: gleich rechts daneben");
  assert.equal(s.active, s.tabs[4].id);
  assert.equal(duplicateTab(s, ALL_ID), s, "alle Blätter gibt es nur einmal");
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

test("verschieben: vor einen Tab oder ans Ende, «alle Blätter» bleibt vorne", () => {
  let s = openTab(openTab(openTab(initialTabs(), 1), 2), 3);
  const [a, b, c] = [1, 2, 3].map((p) => idOf(s, p));
  s = moveTab(s, c, a);
  assert.deepEqual(pages(s), [null, 3, 1, 2]);
  s = moveTab(s, c, null);
  assert.deepEqual(pages(s), [null, 1, 2, 3], "ans Ende");
  assert.equal(moveTab(s, b, c), s, "schon dort: derselbe Zustand");
  assert.equal(moveTab(s, a, ALL_ID), s, "nicht vor «alle Blätter»");
  assert.equal(moveTab(s, ALL_ID, null), s, "«alle Blätter» bleibt");
  assert.equal(moveTab(s, a, "x"), s, "unbekanntes Ziel");
  assert.equal(activePage(moveTab(s, a, null)), 3, "der aktive Tab bleibt aktiv");
  assert.deepEqual(saveTabs(moveTab(s, a, null)).tabs.map((t) => t.page), [2, 3, 1], "Reihenfolge wird gemerkt");
});

test("Blatt-Tab springt auf ein anderes Blatt; die anderen Tabs bleiben", () => {
  let s = openTab(openTab(initialTabs(), 1), 2);
  const id = idOf(s, 2);
  s = retargetTab(s, id, 7);
  assert.deepEqual(pages(s), [null, 1, 7]);
  assert.equal(activePage(s), 7);
  assert.equal(idOf(s, 7), id, "derselbe Tab, dieselbe Ansicht");
  s = retargetTab(s, id, 1);
  assert.deepEqual(pages(s), [null, 1, 1], "auch auf ein Blatt, das schon offen ist");
  assert.equal(s.active, id);
  assert.equal(retargetTab(s, id, 1), s, "dasselbe Blatt: derselbe Zustand");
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
  assert.deepEqual(saved, { tabs: [{ page: 4 }, { page: 9 }, { page: 2 }], active: 1 });
  const back = loadTabs(saved, [2, 4, 9]);
  assert.deepEqual(pages(back), [null, 4, 9, 2]);
  assert.equal(activePage(back), 9);
  const fewer = loadTabs(saved, [2, 4]);
  assert.deepEqual(pages(fewer), [null, 4, 2]);
  assert.equal(fewer.active, ALL_ID);
  assert.deepEqual(loadTabs(null, [1]), initialTabs());
  assert.deepEqual(loadTabs({ pages: "x" }, [1]), initialTabs());
  assert.deepEqual(loadTabs({ tabs: [null, { page: "x" }] }, [1]), initialTabs());
  const twice = openTab(openTab(initialTabs(), 4), 4);
  const back2 = loadTabs(JSON.parse(JSON.stringify(saveTabs(twice))), [4]);
  assert.deepEqual(pages(back2), [null, 4, 4], "dasselbe Blatt zweimal");
  assert.equal(back2.active, back2.tabs[2].id, "der zweite war aktiv");
});

test("lösen: Tab verlässt die Leiste, Nachbar wird aktiv; andocken macht ihn wieder aktiv", () => {
  let s = openTab(openTab(openTab(initialTabs(), 1), 2), 3);
  s = activateTab(s, idOf(s, 2));
  const id = idOf(s, 2);
  s = detachTab(s, id, { x: 10, y: 20, w: 800, h: 600 });
  assert.deepEqual(docked(s).map((t) => t.page), [null, 1, 3]);
  assert.equal(activePage(s), 3, "rechter Nachbar in der Leiste");
  assert.deepEqual(detachTab(s, ALL_ID), s, "alle Blätter bleibt in der Leiste");
  assert.deepEqual(activateTab(s, id), s, "ein gelöster Tab wird im Hauptfenster nicht aktiv");
  s = stepTab(s, 1);
  assert.equal(s.active, ALL_ID, "weiterschalten überspringt den gelösten Tab");
  s = closeTab(s, idOf(s, 1));
  assert.equal(s.active, ALL_ID);
  s = setTabRect(s, id, { x: 50, y: 60, w: 800, h: 600 });
  assert.equal(setTabRect(s, id, { x: 50, y: 60, w: 800, h: 600 }), s, "gleiche Lage: derselbe Zustand");
  s = attachTab(s, id);
  assert.equal(s.active, id);
  assert.equal(s.tabs.find((t) => t.id === id)!.win, undefined);
  assert.deepEqual(s.tabs.find((t) => t.id === id)!.rect, { x: 50, y: 60, w: 800, h: 600 }, "Lage bleibt für das nächste Lösen");
});

test("gelöster Tab springt auf ein Blatt, das in der Leiste aktiv ist: beide bleiben", () => {
  let s = openTab(openTab(initialTabs(), 1), 2);
  const id = idOf(s, 1);
  s = detachTab(s, id);
  assert.equal(activePage(s), 2);
  s = retargetTab(s, id, 2);
  assert.deepEqual(pages(s), [null, 2, 2]);
  assert.equal(activePage(s), 2, "der Tab der Leiste bleibt aktiv");
  assert.equal(s.tabs[1].win, true);
});

test("gelöste Tabs und Fensterlage speichern und laden", () => {
  let s = openTab(openTab(initialTabs(), 4), 9);
  s = detachTab(s, idOf(s, 9), { x: 1, y: 2, w: 3, h: 4 });
  const saved = JSON.parse(JSON.stringify(saveTabs(s)));
  assert.deepEqual(saved, { tabs: [{ page: 4 }, { page: 9, win: true, rect: { x: 1, y: 2, w: 3, h: 4 } }], active: 0 });
  const back = loadTabs(saved, [4, 9]);
  assert.deepEqual(back.tabs.map((t) => [t.page, !!t.win]), [[null, false], [4, false], [9, true]]);
  assert.deepEqual(back.tabs[2].rect, { x: 1, y: 2, w: 3, h: 4 });
  assert.equal(activePage(back), 4);
  assert.deepEqual(loadTabs({ tabs: [{ page: 9, win: true, rect: { x: "a" } }], active: 0 }, [9]).tabs[1], { id: "t1", page: 9, win: true }, "aktiv gemerkt, aber gelöst; Lage unbrauchbar");
});

test("frühere Form (ein Blatt je Tab) lädt weiter", () => {
  const old = { pages: [4, 9, 2], active: 2, wins: [9], rects: { "9": { x: 1, y: 2, w: 3, h: 4 } } };
  const s = loadTabs(old, [2, 4, 9]);
  assert.deepEqual(s.tabs.map((t) => [t.page, !!t.win]), [[null, false], [4, false], [9, true], [2, false]]);
  assert.deepEqual(s.tabs[2].rect, { x: 1, y: 2, w: 3, h: 4 });
  assert.equal(activePage(s), 2);
});

test("a list opens once in a tab next to the active one, closes, moves, and is never detached", () => {
  let s = openTab(initialTabs(), 3);
  s = openListTab(s, "klemmen");
  assert.deepEqual(s.tabs.map((t) => t.list ?? t.page), [null, 3, "klemmen"]);
  const list = s.active;
  assert.ok(!isAll(s.tabs[2]) && isAll(s.tabs[0]));
  s = activateTab(s, ALL_ID);
  s = openListTab(s, "klemmen");
  assert.equal(s.active, list, "the open list becomes active, no second tab");
  assert.equal(s.tabs.length, 3);
  s = moveTab(s, list, s.tabs[1].id);
  assert.deepEqual(s.tabs.map((t) => t.list ?? t.page), [null, "klemmen", 3]);
  assert.equal(detachTab(s, list), s);
  assert.equal(duplicateTab(s, list), s);
  assert.equal(retargetTab(s, list, 3), s);
  assert.equal(pruneTabs(s, [3]), s, "a list tab does not hang on a sheet");
  s = closeTab(s, list);
  assert.deepEqual(s.tabs.map((t) => t.list ?? t.page), [null, 3]);
});

test("list tabs are saved and loaded with the sheet tabs", () => {
  let s = openTab(initialTabs(), 3);
  s = openListTab(s, "kabel");
  const saved = saveTabs(s);
  assert.deepEqual(saved, { tabs: [{ page: 3 }, { page: 0, list: "kabel" }], active: 1 });
  const back = loadTabs(JSON.parse(JSON.stringify(saved)), [3]);
  assert.deepEqual(back.tabs.map((t) => t.list ?? t.page), [null, 3, "kabel"]);
  assert.equal(back.tabs.find((t) => t.id === back.active)?.list, "kabel");
});
