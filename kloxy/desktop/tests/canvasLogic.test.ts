// Logic of the symbol drawing surface (src/symbols/canvas/canvasLogic.ts).
// Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { register } from "node:module";
import { test } from "node:test";
import assert from "node:assert/strict";

register("./tsResolve.mjs", import.meta.url);
// text boxes are measured on a canvas; without one they fall back to half the size per character
(globalThis as { document?: unknown }).document = { createElement: () => ({ getContext: () => null }) };
const L = await import("../src/symbols/canvas/canvasLogic.ts");
const { baseShape } = await import("../src/symbols/canvas/geom.ts");

type Doc = Parameters<typeof L.removeSel>[0];

const field = (x: number, y: number) => ({ field: "tag" as const, rect: [x, y, 40, 10] as [number, number, number, number], size: 10, just: 0, sample: "", src: null });
const doc = (): Doc => ({
  shapes: [baseShape("rect", [0, 0, 10, 10]), baseShape("line", [20, 0, 30, 0])],
  pins: [{ name: "1", x: 0, y: 0, src: null }, { name: "3", x: 50, y: 50, src: null }],
  fields: [field(100, 100)],
});
const view = { zoom: 2, ox: 100, oy: 200 };
const pen = { width: 2, dashed: true, filled: true };

test("fit: nothing while the surface is tiny, else the box is centred and zoom is limited", () => {
  assert.equal(L.fitView([30, 300], [0, 0, 10, 10]), null);
  const v = L.fitView([400, 300], [0, 0, 100, 50])!;
  assert.equal(v.zoom, 3.4, "limited by the width");
  assert.equal(v.ox, 200 - 50 * 3.4);
  assert.equal(v.oy, 150 + 25 * 3.4);
  assert.equal(L.fitView([400, 300], [0, 0, 1, 1])!.zoom, 14, "upper limit");
  assert.equal(L.fitView([400, 300], [0, 0, 5000, 5000])!.zoom, 0.5, "lower limit");
});

test("wheel zoom keeps the point under the pointer", () => {
  const v = L.zoomView(view, 300, 250, -100);
  assert.ok(v.zoom > view.zoom);
  const before = (300 - view.ox) / view.zoom;
  const after = (300 - v.ox) / v.zoom;
  assert.ok(Math.abs(before - after) < 1e-9);
  assert.equal(L.zoomView({ zoom: 30, ox: 0, oy: 0 }, 0, 0, -1000).zoom, 30);
  assert.equal(L.zoomView({ zoom: 0.4, ox: 0, oy: 0 }, 0, 0, 1000).zoom, 0.4);
});

test("pan and screen to drawing coordinates", () => {
  assert.deepEqual(L.panView(view, { x: 10, y: 20, ox: 100, oy: 200 }, 15, 18), { zoom: 2, ox: 105, oy: 198 });
  assert.deepEqual(L.worldPoint(view, 10, 20, 130, 120), [10, 50]);
  assert.deepEqual(L.snapPoint([3.1, 6.3], true), [2.5, 7.5]);
});

test("hits: pins first, the nearest pin, then shapes from the top, then fields", () => {
  const d = doc();
  assert.deepEqual(L.hitAny(d, [0.5, 0.2], 4), { t: "pin", i: 0 });
  assert.equal(L.hitPin(d, [50, 50.1], 4), 1);
  assert.equal(L.hitPin(d, [30, 30], 4), -1);
  assert.deepEqual(L.hitAny(d, [25, 0], 4), { t: "shape", i: 1 });
  assert.deepEqual(L.hitAny(d, [110, 105], 4), { t: "field", i: 0 });
  assert.equal(L.hitAny(d, [300, 300], 4), null);
  assert.equal(L.hitTolerance(100), 0.6);
  assert.equal(L.hitTolerance(2), 3);
});

test("handles are only offered for the selected shape", () => {
  const d = doc();
  assert.equal(L.hitHandle(d, null, [0, 0], 4), -1);
  assert.equal(L.hitHandle(d, { t: "pin", i: 0 }, [0, 0], 4), -1);
  assert.ok(L.hitHandle(d, { t: "shape", i: 1 }, [20, 0], 4) >= 0);
  assert.equal(L.hitHandle(d, { t: "shape", i: 5 }, [20, 0], 4), -1);
});

test("moving the selection changes only that object", () => {
  const d = doc();
  const pin = L.moveSel(d, { t: "pin", i: 1 }, 5, -5);
  assert.deepEqual([pin.pins[1].x, pin.pins[1].y], [55, 45]);
  assert.equal(pin.pins[0], d.pins[0]);
  const f = L.moveSel(d, { t: "field", i: 0 }, 1, 2);
  assert.deepEqual(f.fields[0].rect, [101, 102, 40, 10]);
  const s = L.moveSel(d, { t: "shape", i: 0 }, 2.5, 0);
  assert.equal(s.shapes[1], d.shapes[1]);
  assert.deepEqual(L.anchorOfSel(d, { t: "pin", i: 1 }), [50, 50]);
  assert.deepEqual(L.anchorOfSel(d, { t: "field", i: 0 }), [100, 100]);
});

test("a move lands the anchor on the grid", () => {
  assert.deepEqual(L.snapMove([0, 0], [3.2, 0.9], [0, 0], true), [2.5, 0]);
  const m = L.snapMove([1, 1], [3.24, 0], [0, 0], false);
  assert.ok(Math.abs(m[0] - 3.2) < 1e-9 && m[1] === 0, "off the grid it rounds to 0.1");
});

test("remove, turn and patch helpers", () => {
  const d = doc();
  assert.equal(L.removeSel(d, { t: "pin", i: 0 }).pins.length, 1);
  assert.equal(L.removeSel(d, { t: "field", i: 0 }).fields.length, 0);
  assert.equal(L.removeSel(d, { t: "shape", i: 1 }).shapes.length, 1);
  assert.equal(L.turnDoc(d, null, "mirror").pins.length, 2, "without selection the whole drawing turns");
  assert.equal(L.turnDoc(d, { t: "shape", i: 0 }, "rotate").pins, d.pins, "a selected shape leaves the rest alone");
  assert.equal(L.patchFieldAt(d, 0, { size: 14 }).fields[0].size, 14);
  assert.equal(L.patchPinAt(d, 1, { name: "9" }).pins[1].name, "9");
  assert.deepEqual(L.setShapeNum(baseShape("rect", [1, 2, 3, 4]), 2, 9).nums, [1, 2, 9, 4]);
  assert.equal(L.mapShapeAt(d, 1, (s) => ({ ...s, width: 3 })).shapes[1].width, 3);
});

test("pen: width and dash always, fill only where it makes sense", () => {
  const rect = baseShape("rect", [0, 0, 1, 1]);
  const line = baseShape("line", [0, 0, 1, 1]);
  assert.deepEqual([L.penPatch(rect, { filled: true }).filled, L.penPatch(line, { filled: true }).filled], [true, false]);
  assert.equal(L.penPatch(rect, { width: 3 }).width, 3);
  const open = { ...baseShape("poly", []), closed: false };
  assert.equal(L.penPatch(open, { filled: true }).filled, false);
  assert.equal(L.penPatch({ ...open, closed: true }, { filled: true }).filled, true);
  assert.deepEqual([L.withPen(rect, pen).filled, L.withPen(line, pen).filled, L.withPen(line, pen).width], [true, false, 2]);
});

test("dragging out shapes: too small gives nothing, circles and arcs start at the centre", () => {
  assert.equal(L.spanShape("line", [0, 0], [0.1, 0.1]), null);
  assert.deepEqual(L.spanShape("line", [0, 0], [10, 5])!.nums, [0, 0, 10, 5]);
  assert.equal(L.spanShape("rect", [0, 0], [10, 0.2]), null);
  assert.deepEqual(L.spanShape("rect", [10, 8], [0, 2])!.nums, [0, 2, 10, 6]);
  const c = L.spanShape("circle", [5, 5], [8, 9])!;
  assert.equal(c.kind, "oval");
  assert.deepEqual(c.nums, [0, 0, 10, 10]);
  assert.deepEqual(L.spanShape("arc", [5, 5], [8, 9])!.nums, [0, 0, 10, 10, 270, 180]);
  assert.equal(L.spanShape("circle", [5, 5], [5.2, 5]), null);
});

test("polygon: click rules and shapes", () => {
  const tri: [number, number][] = [[0, 0], [10, 0], [10, 10]];
  assert.equal(L.polyClick([], [1, 1], 1, 4), "add");
  assert.equal(L.polyClick(tri, [0.5, 0.5], 1, 4), "close");
  assert.equal(L.polyClick(tri, [5, 5], 1, 4), "add");
  assert.equal(L.polyClick(tri, [5, 5], 2, 4), "finish");
  assert.equal(L.polyClick(tri, [10, 10], 1, 4), "finish");
  assert.equal(L.polyClick([[0, 0]], [3, 3], 2, 4), "add", "one point cannot be ended");
  assert.deepEqual(L.polyPreview(tri, [1, 1], pen).pts.length, 4);
  const closed = L.polyShape(tri, true, pen);
  assert.deepEqual([closed.closed, closed.filled], [true, true]);
  const open = L.polyShape(tri.slice(0, 2), true, pen);
  assert.deepEqual([open.closed, open.filled], [false, false], "two points cannot close");
});

test("new field, pin and text", () => {
  const d = doc();
  const f = L.withNewField(d, "type", [10, 50]);
  assert.equal(f.fields.length, 2);
  assert.equal(f.fields[1].field, "type");
  assert.deepEqual(f.fields[1].rect, [10, 40, 40, 10]);
  assert.equal(L.withNewField({ ...d, fields: [] }, { text: 2 }, [0, 0]).fields[0].size, 10);
  const p = L.withNewPin(d, [7, 8]);
  assert.deepEqual(p.pins[2], { name: "2", x: 7, y: 8, src: null }, "the free number, not the count");
  const t = L.textShape([5, 20], "K1");
  assert.equal(t.text, "K1");
  assert.equal(t.size, 12);
  assert.deepEqual(t.nums, [5, 8, 14, 12], "box from the text width and the size");
  const r = L.retext(t, "Lampe", 14);
  assert.equal(r.size, 14);
  assert.equal(r.nums[1], t.nums[1], "the corner stays, the box follows the text");
  assert.equal(L.setClosed({ ...baseShape("poly", []), filled: true }, false).filled, false);
});

test("key map", () => {
  assert.deepEqual(L.keyAction("z", true, false, false, false), { k: "undo" });
  assert.deepEqual(L.keyAction("Z", true, true, false, false), { k: "redo" });
  assert.deepEqual(L.keyAction("y", true, false, false, false), { k: "redo" });
  assert.deepEqual(L.keyAction("Enter", false, false, false, true), { k: "finishPoly" });
  assert.equal(L.keyAction("Enter", false, false, false, false), null);
  assert.deepEqual(L.keyAction("Delete", false, false, false, false), { k: "remove" });
  assert.deepEqual(L.keyAction("Backspace", false, false, false, false), { k: "remove" });
  assert.deepEqual(L.keyAction("Escape", false, false, false, false), { k: "escape" });
  assert.deepEqual(L.keyAction("ArrowUp", false, false, true, false), { k: "nudge", dx: 0, dy: 2.5 });
  assert.deepEqual(L.keyAction("ArrowLeft", false, true, true, false), { k: "nudge", dx: -10, dy: 0 });
  assert.equal(L.keyAction("ArrowUp", false, false, false, false), null, "nothing selected");
  assert.equal(L.keyAction("ArrowUp", true, false, true, false), null, "ctrl is not for nudging");
  assert.deepEqual(L.keyAction(" ", false, false, false, false), { k: "space" });
  assert.equal(L.escapeCancels("select", false, false, false), false);
  assert.equal(L.escapeCancels("line", false, false, false), true);
  assert.equal(L.escapeCancels("select", true, false, false), true);
});
