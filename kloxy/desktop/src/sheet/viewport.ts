// Viewport of the sheet view: size, zoom and scroll, with and without camera moves. The camera targets and the step per
// frame are in camera.ts; the state (`zoom`, `scrollX`, `scrollY`) is on the controller.

import type { SheetController } from "./controller";
import { DUR, EASE, reducedMotion, SHARP_MS } from "./motion";
import { LABEL_H, MARGIN, anchorScroll } from "./pageLayout";
import type { Anchor } from "./types";

export function clampZoom(z: number) {
  return Math.min(8, Math.max(0.1, z));
}

/** WebView2 can report fractional noise even at 100% display scale. */
export function pixelRatio() {
  return Math.round((window.devicePixelRatio || 1) * 10000) / 10000;
}

export function resizeView(c: SheetController, w: number, h: number) {
  // hidden tab: do not take size 0, otherwise zoom and images are wrong afterwards
  if (c.suspended || w <= 0 || h <= 0) return;
  const dpr = pixelRatio();
  if (c.dpr !== dpr) c.clearCache();
  else if (c.vw === w && c.vh === h && !c.fitPending && c.base.width > 0) return;
  c.dpr = dpr;
  c.vw = w;
  c.vh = h;
  for (const cv of [c.base, c.over]) {
    cv.width = Math.round(w * c.dpr);
    cv.height = Math.round(h * c.dpr);
    cv.style.width = w + "px";
    cv.style.height = h + "px";
  }
  c.clampScroll();
  c.dirty = true;
  c.overDirty = true;
  c.kick();
  if (c.fitPending) c.fitPage();
}

/** Fits the whole page into the view (page tab); without a size (hidden tab) only at the next `resize`. */
export function fitPageView(c: SheetController) {
  const p = c.pages[0]?.info.paper;
  if (!p || c.vw <= 0 || c.vh <= 0) {
    c.fitPending = true;
    return;
  }
  c.fitPending = false;
  c.setZoom(Math.min((c.vw - 2 * MARGIN) / p[2], (c.vh - 2 * MARGIN - LABEL_H) / p[3]));
  c.scrollTo(0);
}

/** Fits the page width: at once, with `smooth` as a camera move around the middle of the view. */
export function fitWidthView(c: SheetController, smooth: boolean) {
  const maxW = Math.max(...c.pages.map((p) => p.info.paper[2]), 1);
  const z = (c.vw - 2 * MARGIN) / maxW;
  if (smooth) c.zoomFly(z);
  else c.setZoom(z);
}

/** Sets zoom `z` and places the view so that the anchor's page point stays at its screen spot. */
function placeAt(c: SheetController, z: number, a: Anchor) {
  const slot = c.layout(z, 0).find((q) => q.num === a.num);
  const p = c.pages.find((q) => q.info.num === a.num);
  c.zoom = z;
  if (slot && p) ({ x: c.scrollX, y: c.scrollY } = anchorScroll(slot, p.info.paper[3], z, a));
}

/** One step of a running zoom (from camera.ts): the anchor stays fixed, the page is stretched instead of rasterised again. */
export function zoomLiveView(c: SheetController, z: number, a: Anchor, gesture: boolean) {
  placeAt(c, clampZoom(z), a);
  c.clampScroll();
  if (gesture) markZoomGesture(c);
  c.dirty = true;
  c.overDirty = true;
}

/** The stretched image stays until the zoom rests briefly; then it is rasterised sharp again. */
function markZoomGesture(c: SheetController) {
  c.zoomT = performance.now();
  window.clearTimeout(c.sharpTimer);
  c.sharpTimer = window.setTimeout(() => {
    c.sharpTimer = 0;
    c.dirty = true;
    c.kick();
  }, SHARP_MS + 12);
}

/** Sets the zoom at once (test bench, program start); the point under `anchor` (default: middle) stays fixed. */
export function setZoomView(c: SheetController, z: number, anchor?: { x: number; y: number }) {
  c.cam.cancel();
  z = clampZoom(z);
  const a = c.anchorAt(anchor?.x ?? c.vw / 2, anchor?.y ?? c.vh / 2);
  if (a) placeAt(c, z, a);
  else c.zoom = z;
  c.clampScroll();
  c.dirty = true;
  c.overDirty = true;
  c.kick();
  c.onChange();
}

/** Wheel zoom: target = current target times `factor`, the image approaches in about 140 ms; several notches add up. */
export function zoomByView(c: SheetController, factor: number, anchor?: { x: number; y: number }) {
  const ax = anchor?.x ?? c.vw / 2;
  const ay = anchor?.y ?? c.vh / 2;
  const base = c.cam.zoomGoal?.z ?? c.zoom;
  const z = clampZoom(base * factor);
  if (reducedMotion()) return c.setZoom(z, { x: ax, y: ay });
  const prev = c.cam.zoomGoal?.a;
  const a = prev && Math.abs(prev.ax - ax) < 3 && Math.abs(prev.ay - ay) < 3 ? prev : c.anchorAt(ax, ay);
  if (!a) return;
  c.cam.takeOver();
  c.cam.zoomGoal = { z, a };
  c.kick();
}

/** Touchpad pinch and fine wheel steps: direct, without approach (the gesture is already fine). */
export function pinchZoomView(c: SheetController, factor: number, anchor: { x: number; y: number }) {
  c.cam.takeOver();
  const a = c.anchorAt(anchor.x, anchor.y);
  if (!a) return;
  c.zoomLive(c.zoom * factor, a, true);
  c.onChange();
  settleSoon(c);
  c.kick();
}

/** After direct gestures (touchpad) wait briefly, then report the pointer again. */
function settleSoon(c: SheetController) {
  window.clearTimeout(c.settleTimer);
  c.settleTimer = window.setTimeout(() => {
    c.settleTimer = 0;
    if (!c.cam.busy) c.camSettled();
  }, 140);
}

/** Camera move to zoom `z` around the middle of the view (whole page). */
export function zoomFlyView(c: SheetController, z: number) {
  z = clampZoom(z);
  const far = Math.abs(Math.log(z / c.zoom));
  const a = c.anchorAt(c.vw / 2, c.vh / 2);
  if (!a || reducedMotion() || far < 0.002) return c.setZoom(z);
  c.cam.takeOver();
  c.cam.zoomAnim = { z0: c.zoom, z1: z, a, t0: performance.now(), dur: Math.min(DUR.slow + 140, DUR.slow + far * 90), ease: EASE.inOut };
  c.kick();
}

/** Camera move to a scroll position (page jump, focus); the duration grows with the distance. */
export function flyToView(c: SheetController, x: number, y: number) {
  const H = Math.max(0, c.contentHeight() - c.vh);
  const W = Math.max(0, c.contentWidth() - c.vw);
  x = Math.max(0, Math.min(x, W));
  y = Math.max(0, Math.min(y, H));
  const dist = Math.hypot(x - c.scrollX, y - c.scrollY);
  if (dist < 1) return;
  if (reducedMotion() || dist < 3) return c.scrollTo(y, x);
  c.cam.takeOver();
  c.cam.scrollAnim = { x0: c.scrollX, y0: c.scrollY, x1: x, y1: y, t0: performance.now(), dur: Math.min(420, 170 + dist * 0.09) };
  // load the target right away, so it is not white on arrival (the pages in between load only after the move)
  if (c.autoLoad) for (const s of c.layout()) if (s.top + s.h > y && s.top - LABEL_H < y + c.vh) void c.load(s.num);
  c.kick();
}

/** Scrolls by `dx`, `dy` (wheel): notches glide to the target, fine values (touchpad) act at once. */
export function scrollByView(c: SheetController, dx: number, dy: number, smooth: boolean) {
  c.cam.takeOver(true);
  if (!smooth || reducedMotion()) {
    c.cam.glide = null;
    c.scrollX += dx;
    c.scrollY += dy;
    c.clampScroll();
    c.dirty = true;
    c.overDirty = true;
    settleSoon(c);
    c.kick();
    return;
  }
  const W = Math.max(0, c.contentWidth() - c.vw);
  const H = Math.max(0, c.contentHeight() - c.vh);
  const g = c.cam.glide ?? { x: c.scrollX, y: c.scrollY };
  c.cam.glide = { x: Math.max(0, Math.min(g.x + dx, W)), y: Math.max(0, Math.min(g.y + dy, H)) };
  c.kick();
}

/** Scrolls at once (program start, test bench); ends running moves. */
export function scrollToView(c: SheetController, y: number, x: number) {
  c.cam.cancel();
  c.scrollX = x;
  c.scrollY = y;
  c.clampScroll();
  c.dirty = true;
  c.overDirty = true;
  c.kick();
}
