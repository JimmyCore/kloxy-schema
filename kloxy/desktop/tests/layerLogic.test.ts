// Grid steps, visibility and mark sizes of the sheet-bound overlay layers (src/sheet/layerLogic.ts).
// Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { ResidentPages, PageCache, fitsPageBitmap, SIM_CACHE_PX } from "../src/sheet/pageCache.ts";
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  cloudBump,
  firstLine,
  GRID_MIN_PX,
  gridDisplayStep,
  gridStepFor,
  gridTileSize,
  inFrameSpan,
  insideEdge,
  isMajorLine,
  junctionRadius,
  lastLine,
  localDotAlpha,
  localGridReach,
  pageVisible,
  pinRadius,
  strokeCenter,
  visibleColumns,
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

test("grid columns stay aligned when panning, including partially visible crosses", () => {
  assert.deepEqual(visibleColumns(20, 800, 1, 200, 35, 10), [-3, 16]);
  assert.deepEqual(visibleColumns(-10004, 800, 2, 20000, 0, 10), [500, 540]);
  const [first, last] = visibleColumns(-8000, 800, 1, 1200, 20, 10);
  assert.ok(first > last);
});

test("the repeat period tracks fractional zoom independently of pixel rounding, with bounded memory", () => {
  const tile = gridTileSize(12.405, 1.25, 5, 1500)!;
  assert.equal(tile.span, 12.405 * 5);
  assert.equal(tile.size, 156);
  assert.equal(gridTileSize(10, 1, 0, 500)?.period, 1);
  assert.equal(gridTileSize(8, 2, 30, 10000), null);
  assert.equal(gridTileSize(12, 1, 5, 16), null);
});

test("thin grid lines align to physical pixels at common Windows display scales", () => {
  for (const dpr of [1, 1.25, 1.5, 2]) {
    const x = strokeCenter(23.46, 1, dpr);
    assert.ok(Math.abs(x - 23.46) * dpr <= 0.5);
    assert.equal((x * dpr) % 1, Math.round(dpr) % 2 ? 0.5 : 0);
  }
});

test("simulation pages stay within the texture budget and evict the least recently used page", () => {
  assert.ok(fitsPageBitmap(2000, 3000, SIM_CACHE_PX / 2));
  assert.ok(!fitsPageBitmap(2000.1, 3000, SIM_CACHE_PX / 2));
  assert.ok(!fitsPageBitmap(8193, 1));
  const cache = new PageCache(200);
  const page = { width: 10, height: 10 } as OffscreenCanvas;
  cache.store(1, "7|1|", page, 1);
  cache.store(2, "7|1|", page, 1);
  assert.ok(cache.lookup(1, 7, ""));
  cache.store(3, "7|1|", page, 1);
  assert.equal(cache.px, 200);
  assert.equal(cache.any(2), undefined);
  assert.equal(cache.lookup(1, 8, ""), undefined);
  cache.clear();
  assert.equal(cache.px, 0);
});

test("a scan retains only the recent drawing pages and protects the viewport", () => {
  const pages = new ResidentPages();
  const retained = new Set<number>();
  for (let num = 1; num <= 500; num++) {
    retained.add(num);
    for (const evicted of pages.add(num, 65536, () => new Set([1]))) retained.delete(evicted);
    assert.ok(retained.size <= 12);
  }
  assert.ok(retained.has(1));
  assert.ok(retained.has(500));
  assert.equal(retained.size, 12);
});

test("decoded page budget accounts for replacement, recency and oversized navigation targets", () => {
  const pages = new ResidentPages(3, 10);
  const none = () => new Set<number>();
  pages.add(1, 6, none);
  pages.add(1, 4, none);
  pages.add(2, 6, none);
  pages.touch(1);
  assert.deepEqual(pages.add(3, 5, none), [2]);
  assert.deepEqual(pages.add(4, 20, () => new Set([1])), [3]);
  pages.drop(1);
  assert.deepEqual(pages.add(5, 2, none), [4]);
});
