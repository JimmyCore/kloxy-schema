// Readout, pointer calm and jump-target timing of the overlay (src/sheet/overlayLogic.ts).
// Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  calmTarget,
  cornerArm,
  crispPx,
  crosshairArm,
  deltaOf,
  deltaText,
  dragLines,
  fadeAlpha,
  flashDone,
  flashProgress,
  hoverWithoutSelection,
  num1,
  OFF_SHEET,
  readoutBoxHeight,
  readoutBoxWidth,
  readoutOrigin,
  snapReadoutLines,
  trackEnd,
  trackLength,
} from "../src/sheet/overlayLogic.ts";
import type { Item } from "../src/sheet/decode.ts";

test("numbers use the decimal comma and a real minus sign", () => {
  assert.equal(num1(1.25), "1,3");
  assert.equal(num1(-2), "−2,0");
  assert.equal(deltaText([10, -0.04]), "Δx 10,0  Δy 0,0");
});

test("the offset is the drag, else the way of the wire, never for feeder and kit", () => {
  const pv: [number, number, number, number][] = [[1, 2, 3, 4], [3, 4, 10, 8]];
  assert.deepEqual(deltaOf([5, 6], pv, "line"), [5, 6]);
  assert.deepEqual(deltaOf(null, pv, "line"), [9, 6]);
  assert.equal(deltaOf(null, pv, "feeder"), null);
  assert.equal(deltaOf(null, pv, "kit"), null);
  assert.equal(deltaOf(null, [], "line"), null);
});

test("calm pointer: fast only counts right after the last event", () => {
  assert.equal(calmTarget(100, 50, 0.2), 1);
  assert.equal(calmTarget(100, 50, 0.9), 0);
  assert.equal(calmTarget(200, 50, 0.9), 1, "stale speed is ignored");
});

test("fade keeps a line visible while moving", () => {
  assert.equal(fadeAlpha(0), 0.55);
  assert.equal(fadeAlpha(1), 1);
});

test("snap readout: off sheet wins, a wire shows one line, otherwise three", () => {
  assert.deepEqual(snapReadoutLines(true, "line", "Anschluss", "100 mm", null, 1), [{ t: OFF_SHEET, a: 1 }]);
  assert.deepEqual(snapReadoutLines(false, "line", "Anschluss", "100 mm", [1, 2], 1), [{ t: "Anschluss, 100 mm", a: 1 }]);
  assert.deepEqual(snapReadoutLines(false, "line", "", "100 mm", null, 0), [{ t: "100 mm", a: 0.55 }]);
  const three = snapReadoutLines(false, "move", "Endpunkt", "", [1, -2], 0.5);
  assert.equal(three.length, 3);
  assert.deepEqual(three[0], { t: "Endpunkt", a: 0.5 });
  assert.deepEqual(three[1], { t: "", a: 0 });
  assert.equal(three[2].t, "Δx 1,0  Δy −2,0");
  assert.equal(three[2].a, fadeAlpha(0.5));
  assert.deepEqual(snapReadoutLines(false, "move", "", "", null, 1)[0], { t: "", a: 0 });
});

test("the readout box grows in steps of 12 and flips at the view edge", () => {
  assert.equal(readoutBoxWidth(60), 72);
  assert.equal(readoutBoxWidth(61), 84);
  assert.equal(readoutBoxHeight(3), 51);
  assert.equal(readoutOrigin(100, 50, 800), 114);
  assert.equal(readoutOrigin(790, 50, 800), 790 - 14 - 50);
  assert.equal(readoutOrigin(732, 50, 800), 746, "fits exactly");
  assert.equal(readoutOrigin(733, 50, 800), 733 - 64);
});

test("crosshair and brackets", () => {
  assert.equal(crispPx(10.2, 2), 10.25);
  assert.equal(crispPx(10.4, 1), 10.5);
  assert.equal(crosshairArm(true, 800, 600, 7), 800);
  assert.equal(crosshairArm(false, 800, 600, 7), 19);
  assert.equal(cornerArm(0, 100, 100, 0), 10);
  assert.equal(cornerArm(0, 12, 100, 0), 5);
  assert.equal(cornerArm(0, 32, 100, 0), 8);
});

test("a tracking line is extended beyond the pointer, a zero length is safe", () => {
  assert.equal(trackLength(0, 0, 3, 4), 5);
  assert.equal(trackLength(1, 1, 1, 1), 1);
  assert.equal(trackEnd(0, 3, 5, 40), 27);
  assert.equal(trackEnd(1, 1, 1, 40), 1);
});

test("the hover set drops selected objects only on the selection page", () => {
  const hover = new Set([1, 2, 3]);
  assert.deepEqual([...hoverWithoutSelection(hover, new Set([2]), true)], [1, 3]);
  assert.equal(hoverWithoutSelection(hover, new Set([2]), false), hover);
  assert.equal(hoverWithoutSelection(hover, new Set(), true), hover);
});

test("drag lines take the stroke of their object, else a thin black one", () => {
  const stroke = { width: 2, color: "rgb(1,2,3)", dash: [] as number[] };
  const items: Item[] = [{ k: 0, obj: 7, closed: false, pts: new Float32Array([0, 0, 1, 1]), stroke, fill: null }];
  const lines = dragLines(items, { change: [[7, [0, 0, 5, 5]]], add: [[[1, 1, 2, 2], 9]] });
  assert.equal(lines.length, 2);
  assert.equal(lines[0].k === 0 && lines[0].stroke, stroke);
  assert.deepEqual(lines[1].k === 0 && lines[1].stroke, { width: 1, color: "rgb(0,0,0)", dash: [] });
  assert.deepEqual([...(lines[0].k === 0 ? lines[0].pts : [])], [0, 0, 5, 5]);
  assert.equal(lines[0].obj, -2);
});

test("the jump-target frame waits for its page, fades in 1.2 s and gives up after 5 s", () => {
  assert.equal(flashProgress(-1, 500), 0);
  assert.equal(flashProgress(1000, 1600), 0.5);
  assert.equal(flashDone(0, -1, 0, 4000), false);
  assert.equal(flashDone(0, -1, 0, 5001), true);
  assert.equal(flashDone(1, 1000, 0, 2200), true);
  assert.equal(flashDone(0.5, 1000, 0, 99999), false, "a running frame has no timeout");
});
