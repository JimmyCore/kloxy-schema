// Page layout of the sheet view and the input queue (src/sheet/pageLayout.ts, src/sheet/inputQueue.ts).
// Run: `node --test "tests/*.test.ts"` in the desktop folder.

import { test } from "node:test";
import assert from "node:assert/strict";
import { visibleSlots, pageAtMiddle, GAP, LABEL_H, MARGIN, anchorScroll, contentHeight, contentWidth, maxScroll, nearestSlot, sheetAt, slots } from "../src/sheet/pageLayout.ts";
import { enqueue } from "../src/sheet/inputQueue.ts";

const a3 = { num: 101, paper: [0, 0, 1680, 1188] };
const a4 = { num: 102, paper: [0, 0, 840, 1188] };

test("pages stack top to bottom, narrower ones centred on the widest", () => {
  const s = slots([a3, a4], 0.5, 0, 500);
  const cw = 1680 * 0.5 + 2 * MARGIN;
  assert.equal(contentWidth([a3, a4], 0.5, 500), cw);
  assert.deepEqual(s[0], { num: 101, top: MARGIN + LABEL_H, left: MARGIN, w: 840, h: 594 });
  assert.equal(s[1].top, MARGIN + LABEL_H + 594 + GAP + LABEL_H);
  assert.equal(s[1].left, (cw - 420) / 2, "centred");
  assert.equal(contentHeight([a3, a4], 0.5), 2 * MARGIN + GAP + 2 * LABEL_H + 2 * 594);
  assert.equal(contentWidth([a4], 0.1, 2000), 2000, "at least the view");
  assert.equal(contentHeight([], 1), 0);
});

test("the point under the pointer is in page pt with y up", () => {
  const s = slots([a3, a4], 0.5, 0, 500);
  const ph = () => 1188;
  const top = s[0].top;
  assert.deepEqual(sheetAt(s, ph, 0, 0.5, MARGIN + 100, top + 50), { num: 101, x: 200, y: 1088, paperH: 1188 });
  assert.equal(sheetAt(s, ph, 0, 0.5, MARGIN - 10, top), null, "beside the page");
  assert.equal(sheetAt(s, ph, 0, 0.5, MARGIN - 3, top)?.num, 101, "4 px slack");
  assert.equal(nearestSlot(s, 0, 0)?.num, 101);
  assert.equal(nearestSlot(s, 0, 99999)?.num, 102);
});

test("a zoom anchor stays at its screen spot", () => {
  const z = 2;
  const slot = slots([a3], z, 0, 500)[0];
  const a = { num: 101, px: 100, py: 1000, ax: 300, ay: 200 };
  const sc = anchorScroll(slot, 1188, z, a);
  // the anchor's page point lands on (ax, ay) after scrolling
  assert.equal(slot.left - sc.x + a.px * z, a.ax);
  assert.equal(slot.top - sc.y + (1188 - a.py) * z, a.ay);
  assert.deepEqual(maxScroll(1000, 3000, 800, 600), { x: 200, y: 2400 });
  assert.deepEqual(maxScroll(500, 300, 800, 600), { x: 0, y: 0 });
});

test("a waiting move is replaced, clicks keep their order", () => {
  const q: { kind: string; x: number }[] = [];
  enqueue(q, { kind: "move", x: 1 });
  enqueue(q, { kind: "move", x: 2 });
  assert.deepEqual(q, [{ kind: "move", x: 2 }]);
  enqueue(q, { kind: "down", x: 3 });
  enqueue(q, { kind: "move", x: 4 });
  enqueue(q, { kind: "move", x: 5 });
  assert.deepEqual(q.map((e) => e.x), [2, 3, 5]);
});

test("visible range and current sheet match a full scan at edges and in gaps", () => {
  const pages = Array.from({ length: 500 }, (_, num) => ({ num: num + 1, paper: [0, 0, 100, 70 + num % 9] }));
  const layout = slots(pages, 0.75, 0, 800);
  for (const s of [layout[0], layout[253], layout[499]]) {
    for (const y of [s.top - LABEL_H - 1, s.top - LABEL_H, s.top, s.top + s.h, s.top + s.h + GAP, s.top + s.h + LABEL_H]) {
      assert.deepEqual(visibleSlots(layout, y, 420), layout.filter(p => p.top + p.h >= y - LABEL_H && p.top <= y + 420 + LABEL_H));
      assert.equal(pageAtMiddle(layout, y), layout.filter(p => p.top - LABEL_H <= y).at(-1)?.num ?? 1);
    }
  }
  assert.deepEqual(visibleSlots([], 0, 500), []);
  assert.equal(pageAtMiddle([], 0), 0);
});
