// Logic of the check windows (src/check/checkLogic.ts). Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  aimScroll,
  buildStandard,
  centre,
  cloudRadius,
  cloudRect,
  compareZoom,
  fmtDate,
  frozenRevs,
  hasOwnBox,
  isDirty,
  isPageInput,
  lastFrozenId,
  markTarget,
  parsePage,
  revLabel,
  roleView,
  setLock,
  sideBox,
  simDeviceTitle,
  simHint,
  simKindLabel,
  TERMINAL_INSERT,
  toForm,
} from "../src/check/checkLogic.ts";
import type { Standard, StdEdit } from "../src/check/ipc.ts";
import type { RevRow } from "../src/project/ipc.ts";

const std = (o: Partial<Standard> = {}): Standard => ({
  version: 3,
  name: "Firma",
  check_texts: true,
  texts: [{ kind: "tag", size: 8, font: "Arial", bold: true }, { kind: "text", size: null, font: null, bold: null }],
  check_wires: true,
  wire_width: 1.5,
  check_grid: true,
  grid: 10,
  check_terminals: true,
  terminal_tolerance: 20,
  terminal_insert: "next",
  locks: [],
  values: {},
  check_bands: true,
  bands: { cable: 40, device: 60 },
  check_tags: true,
  tag_profile: "din40719",
  check_symbols: false,
  symbol_map: [{ from: "ETM017", to: "FAM101" }],
  symbol_roles: { motor: "FE1" },
  symbol_scales: { motor: 150 },
  folders: ["A", "B"],
  log: [],
  ...o,
});

const edit = (s: Standard = std(), exists = true): StdEdit => ({
  exists,
  dir: "C:/firma",
  standard: s,
  text_kinds: [["tag", "Kennzeichen"], ["text", "Text 1"]],
  profiles: [["din40719", "DIN 40719"]],
});

test("fmtDate shortens ISO dates and leaves anything else", () => {
  assert.equal(fmtDate("2026-12-09"), "09.12.26");
  assert.equal(fmtDate("09.12.2026"), "09.12.2026");
  assert.equal(fmtDate(""), "");
  assert.equal(fmtDate("26-12-09"), "26-12-09", "needs a four digit year");
});

const rev = (id: string, frozen: boolean, o: Partial<RevRow> = {}): RevRow => ({ id, index: id.toUpperCase(), date: "2026-01-02", author: "", title: "", status: "", frozen, changes: 0, pages: [], ...o });

test("revisions: label and the released ones", () => {
  assert.equal(revLabel({ index: "B", date: "2026-03-04", title: "" }), "Index B, 04.03.26");
  assert.equal(revLabel({ index: "B", date: "2026-03-04", title: "Pumpe neu" }), "Index B, 04.03.26, Pumpe neu");
  const list = [rev("a", true), rev("b", true), rev("c", false)];
  assert.deepEqual(frozenRevs(list).map((r) => r.id), ["a", "b"]);
  assert.equal(lastFrozenId(list), "b");
  assert.equal(lastFrozenId([rev("c", false)]), "");
  assert.equal(lastFrozenId([]), "");
});

test("page input: positive numbers only, at most five digits", () => {
  assert.equal(parsePage("12"), 12);
  assert.equal(parsePage("0"), null);
  assert.equal(parsePage("-3"), null);
  assert.equal(parsePage(""), null, "an empty field is no page");
  assert.equal(parsePage("abc"), null);
  assert.equal(isPageInput(""), true);
  assert.equal(isPageInput("99999"), true);
  assert.equal(isPageInput("123456"), false);
  assert.equal(isPageInput("1a"), false);
});

test("toForm shows missing values as empty fields and bold as 0/1/2", () => {
  const e = edit(std({ texts: [{ kind: "tag", size: 8, font: "Arial", bold: true }, { kind: "text", size: null, font: null, bold: false }] }));
  const f = toForm(e, "note");
  assert.deepEqual(f.sizes, ["8", ""]);
  assert.deepEqual(f.fonts, ["Arial", ""]);
  assert.deepEqual(f.bold, [2, 1]);
  assert.equal(toForm(edit(std({ texts: [] }))).bold.join(), "0,0", "no entry: any");
  assert.equal(f.wire, "1.5");
  assert.equal(f.cable, "40");
  assert.equal(f.folders, "A\nB");
  assert.deepEqual(f.map, [["ETM017", "FAM101"]]);
  assert.deepEqual(f.roles, { motor: "FE1" });
  assert.deepEqual(f.scales, { motor: 150 });
  assert.notEqual(f.roles, e.standard.symbol_roles, "the form owns its copy");
  assert.equal(f.note, "note");
});

test("buildStandard returns the stored rules for an untouched form", () => {
  const e = edit();
  const built = buildStandard(toForm(e));
  assert.deepEqual(built, e.standard);
  assert.equal(isDirty(built, toForm(e)), false);
});

test("changing a company numbering lock alone enables saving and keeps the stored baseline", () => {
  const f = toForm(edit());
  f.draft = { ...f.draft, locks: [TERMINAL_INSERT] };
  const changed = buildStandard(f);
  assert.equal(isDirty(changed, f), true);
  assert.deepEqual(f.e.standard.locks, []);
  f.draft = { ...f.draft, locks: [] };
  assert.equal(isDirty(buildStandard(f), f), false);
});

test("buildStandard reads edited fields, with a decimal comma", () => {
  const f = toForm(edit(std({ texts: [{ kind: "tag", size: 8, font: "Arial", bold: true }] })));
  f.wire = "2,5";
  f.sizes = ["10", "9"];
  f.fonts = [" Arial ", "  "];
  f.bold = [1, 0];
  f.folders = " X \n\n Y\n";
  f.map = [[" a1 ", " b1"], ["", "z"], ["c", " "]];
  f.roles = { zeta: "fe2 ", alpha: " fe1", empty: "  " };
  const built = buildStandard(f);
  assert.ok(typeof built !== "string");
  assert.equal(built.wire_width, 2.5);
  assert.deepEqual(built.texts, [{ kind: "tag", size: 10, font: "Arial", bold: false }, { kind: "text", size: 9, font: null, bold: null }], "kinds without a stored entry are added");
  assert.deepEqual(built.folders, ["X", "Y"]);
  assert.deepEqual(built.symbol_map, [{ from: "A1", to: "B1" }], "half-filled pairs are dropped, ids upper-cased");
  assert.deepEqual(Object.keys(built.symbol_roles), ["alpha", "zeta"], "sorted by role, empty picks dropped");
  assert.deepEqual(built.symbol_roles, { alpha: "FE1", zeta: "FE2" });
  f.scales = { zeta: 200, alpha: 100, beta: 50, gamma: 0 };
  const sized = buildStandard(f) as Standard;
  assert.deepEqual(Object.entries(sized.symbol_scales), [["beta", 50], ["zeta", 200]], "sorted by role, library size and empty picks dropped");
  assert.equal(isDirty(built, f), true, "differs from the stored rules");
});

test("buildStandard: empty number fields fall back to the defaults", () => {
  const f = toForm(edit());
  f.wire = "";
  f.grid = " ";
  f.tol = "";
  f.cable = "";
  f.device = "";
  const built = buildStandard(f);
  assert.ok(typeof built !== "string");
  assert.deepEqual([built.wire_width, built.grid, built.terminal_tolerance, built.bands.cable, built.bands.device], [1, 10, 20, 40, 60]);
});

test("buildStandard rejects bad numbers and contradictions with a message", () => {
  const bad = (change: (f: ReturnType<typeof toForm>) => void) => {
    const f = toForm(edit());
    change(f);
    return buildStandard(f);
  };
  assert.equal(bad((f) => (f.wire = "x")), "Strichstärke: „x“ ist keine Zahl");
  assert.equal(bad((f) => (f.sizes = ["0", ""])), "Kennzeichen: „0“ ist keine Zahl", "zero is no size");
  assert.equal(bad((f) => (f.sizes = ["", "-2"])), "Text 1: „-2“ ist keine Zahl");
  assert.equal(bad((f) => (f.grid = "1e999")), "Raster: „1e999“ ist keine Zahl");
  assert.equal(bad((f) => (f.wire = "0.5")), "Strichstärke mindestens 1 pt: dünnere Linien gelten nicht als Leitung.");
  assert.equal(bad((f) => ((f.cable = "60"), (f.device = "60"))), "Das Feldgerät muss unter dem Kabel liegen: Geräteabstand grösser als Kabelabstand.");
  assert.equal(isDirty("some error", toForm(edit())), true, "an invalid form counts as changed");
});

test("a standard that was never saved is always dirty", () => {
  const e = edit(std(), false);
  assert.equal(isDirty(buildStandard(toForm(e)), toForm(e)), true);
});

test("roleView: the pick wins, else the default; a pick outside the choices is foreign", () => {
  const row = { key: "motor", default: { id: "D1", name: "Motor" }, choices: [{ id: "C1", name: "A" }, { id: "C2", name: "B" }] };
  assert.deepEqual(roleView(row, {}), { pick: "", shown: "D1", foreign: false });
  assert.deepEqual(roleView(row, { motor: "C2" }), { pick: "C2", shown: "C2", foreign: false });
  assert.deepEqual(roleView(row, { motor: "X9" }), { pick: "X9", shown: "X9", foreign: true });
  assert.deepEqual(roleView({ ...row, default: null }, {}), { pick: "", shown: "", foreign: false });
});

test("simulation texts", () => {
  assert.match(simHint(false, null), /^Färbt die Leitungen/);
  assert.equal(simHint(true, null), "Klick auf eine Leitung zeigt ihr Potential über alle Blätter.");
  assert.equal(simHint(true, { pot: 1, name: "L1", live: ["L1", "N"], pages: [1, 2] }), "Potential L1, Spannung von L1/N, Blätter 1, 2");
  assert.equal(simHint(true, { pot: 2, name: "", live: [], pages: [3] }), "Potential (ohne Namen), spannungslos, Blätter 3");
  assert.match(simDeviceTitle("spule"), /^Die Spule/);
  assert.match(simDeviceTitle("last"), /^Die Last/);
  assert.match(simDeviceTitle("taster"), /^Klick schaltet/);
  assert.match(simDeviceTitle("schutz"), /^Klick schaltet/);
  assert.deepEqual((["spule", "taster", "schutz", "last"] as const).map(simKindLabel), ["Spule", "Taster", "Schutz", "Last"]);
});

test("a mark leads to its box (grown by 5), or just to its page", () => {
  assert.deepEqual(centre([0, 0, 10, 20]), [5, 10]);
  assert.deepEqual(markTarget({ page: 3, new_box: [10, 20, 30, 40], old_box: [0, 0, 1, 1] }), { page: 3, box: [5, 15, 35, 45] }, "the new box wins");
  assert.deepEqual(markTarget({ page: 3, new_box: null, old_box: [10, 20, 30, 40] }), { page: 3, box: [5, 15, 35, 45] });
  assert.deepEqual(markTarget({ page: 3, new_box: null, old_box: null }), { page: 3, box: null });
});

test("comparison zoom and the cloud geometry", () => {
  assert.equal(compareZoom("1", 500, 1000), 1);
  assert.equal(compareZoom("2", 500, 1000), 2);
  assert.equal(compareZoom("fit", 504, 1000), 0.5, "the box minus 4 px across the paper");
  assert.equal(compareZoom("fit", 100, 1000), 0.2, "never narrower than 200 px");
  const box: [number, number, number, number] = [100, 200, 300, 400];
  assert.deepEqual(sideBox({ old_box: box, new_box: null }, "cur"), box, "the other side's box when it has none");
  assert.equal(sideBox({ old_box: null, new_box: null }, "old"), null);
  assert.deepEqual(sideBox({ old_box: [1, 1, 2, 2], new_box: box }, "old"), [1, 1, 2, 2]);
  assert.deepEqual(sideBox({ old_box: [1, 1, 2, 2], new_box: box }, "cur"), box);
  assert.equal(hasOwnBox({ old_box: box, new_box: null }, "old"), true);
  assert.equal(hasOwnBox({ old_box: box, new_box: null }, "cur"), false);
  // page 1000 high at zoom 2, margin 5: the canvas y axis points down, so the box top (y=400) lands at (1000-405)*2
  assert.deepEqual(cloudRect(box, 1000, 2), { x0: 190, x1: 610, y0: 1190, y1: 1610 });
  assert.equal(cloudRadius({ x0: 0, y0: 0, x1: 10, y1: 10 }), 6, "small clouds get the minimum");
  assert.equal(cloudRadius({ x0: 0, y0: 0, x1: 100, y1: 80 }), 14, "large ones the maximum");
  assert.equal(cloudRadius({ x0: 0, y0: 0, x1: 60, y1: 36 }), 8);
  assert.deepEqual(aimScroll([100, 200, 300, 400], 1000, 2, 400, 300), { left: 200 * 2 - 200, top: (1000 - 300) * 2 - 150 });
});

test("setLock fixes and frees a key without touching the others", () => {
  assert.deepEqual(setLock(["b.x"], TERMINAL_INSERT, true), ["b.x", TERMINAL_INSERT]);
  assert.deepEqual(setLock([TERMINAL_INSERT, "b.x"], TERMINAL_INSERT, false), ["b.x"]);
  assert.deepEqual(setLock([], TERMINAL_INSERT, false), []);
});
