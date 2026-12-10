// Grid steps, visibility and mark sizes of the sheet-bound overlay layers (src/sheet/layerLogic.ts).
// Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import {
  cloudBump,
  firstLine,
  GRID_MIN_PX,
  gridDisplayStep,
  gridStepFor,
  inFrameSpan,
  insideEdge,
  isMajorLine,
  junctionRadius,
  lastLine,
  localDotAlpha,
  localGridReach,
  pageVisible,
  pinRadius,
  visibleYHigh,
  visibleYLow,
} from "../src/sheet/layerLogic.ts";

test("the grid gets coarser until two lines are far enough apart", () => {
  assert.equal(gridDisplayStep(10, 1), 10);
  assert.equal(gridDisplayStep(10, 0.5), 20, "10 * 0.5 = 5 px is too tight: next multiple");
  assert.equal(gridDisplayStep(10, 0.1), 100);
  assert.ok(gridDisplayStep(2.5, 0.1) * 0.1 >= GRID_MIN_PX);
  assert.equal(gridDisplayStep(0, 1), 10);
  assert.equal(gridDisplayStep(5, 0), 5);
});

test("the grid step falls back from the set one to the sheet and to 10", () => {
  assert.equal(gridStepFor(20, 5, 1), 20);
  assert.equal(gridStepFor(0, 5, 2), 5);
  assert.equal(gridStepFor(0, 5, 1), 10, "5 px apart is too tight");
  assert.equal(gridStepFor(0, undefined, 1), 10);
  assert.equal(gridStepFor(0, 0, 1), 10);
});

test("main lines repeat every n-th index, also below zero", () => {
  assert.equal(isMajorLine(0, 5), true);
  assert.equal(isMajorLine(-5, 5), true);
  assert.equal(isMajorLine(-3, 5), false);
  assert.equal(isMajorLine(10, 1), false);
  assert.equal(isMajorLine(10, 0), false);
});

test("page visibility and the visible part of a page", () => {
  assert.equal(pageVisible(-50, 100, 600), true);
  assert.equal(pageVisible(-150, 100, 600), false);
  assert.equal(pageVisible(601, 100, 600), false);
  assert.equal(pageVisible(600, 100, 600), true);
  // page 1000 high at zoom 1, top edge at -200 in a view of 600: visible y from 200 to 800 up from the bottom edge
  assert.equal(visibleYLow(1000, 600, -200, 1), 200);
  assert.equal(visibleYHigh(1000, -200, 1), 800);
  assert.equal(visibleYLow(1000, 600, 50, 1), 450, "page top inside the view: lower part is cut");
  assert.equal(visibleYHigh(1000, 50, 1), 1000);
  assert.equal(visibleYLow(100, 600, 0, 1), 0);
});

test("grid line indices from the zero point", () => {
  assert.equal(firstLine(0, 5, 10) + 0, 0, "ceil of -0.5 is -0");
  assert.equal(firstLine(0, -5, 10), 1);
  assert.equal(lastLine(100, 5, 10), 9);
  assert.equal(lastLine(100, 0, 10), 10);
});

test("local grid dots fade out with distance and vanish at the reach", () => {
  const reach = localGridReach(10, 2);
  assert.equal(reach, 54);
  assert.equal(localDotAlpha(0, reach), 1);
  assert.equal(localDotAlpha(reach / 2, reach), 0.25);
  assert.equal(localDotAlpha(reach, reach), 0);
  assert.equal(localDotAlpha(reach * 0.99, reach), 0);
});

test("mark sizes stay within their limits", () => {
  assert.equal(pinRadius(0.1), 2);
  assert.equal(pinRadius(10), 4);
  assert.ok(Math.abs(pinRadius(1) - 2.6) < 1e-9);
  assert.equal(junctionRadius(0), 2.6);
  assert.equal(junctionRadius(10), 4.5);
  assert.equal(cloudBump(10, 10), 6);
  assert.equal(cloudBump(100, 100), 14);
  assert.equal(cloudBump(60, 60), 10);
});

test("axis and column lines", () => {
  assert.equal(insideEdge(0, 100), false);
  assert.equal(insideEdge(50, 100), true);
  assert.equal(insideEdge(100, 100), false);
  assert.equal(inFrameSpan(10, 10, 100), true);
  assert.equal(inFrameSpan(9.6, 10, 100), true);
  assert.equal(inFrameSpan(9.4, 10, 100), false);
  assert.equal(inFrameSpan(110.4, 10, 100), true);
  assert.equal(inFrameSpan(110.6, 10, 100), false);
});
