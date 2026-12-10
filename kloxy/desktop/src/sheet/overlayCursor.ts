// Pointer feedback in the overlay: snap mark, crosshair and the small readout next to the pointer.

import type { SheetController } from "./controller";
import { crispPx, crosshairArm, deltaOf, deltaText, fadeAlpha, OFF_SHEET, READOUT_MIN_ALPHA, readoutBoxHeight, readoutBoxWidth, readoutOrigin, snapReadoutLines, type ReadoutLine } from "./overlayLogic";
import { glowOff, glowOn, type Paint } from "./overlayPaint";
import type { SnapKind } from "./snapKind";

const MONO = '11px "Cascadia Mono", Consolas, monospace';

/** Shape of the snap mark per kind (like AutoCAD): pin circle, end point square, on wire diamond, intersection X, track small cross; grid a dot, free nothing. */
function snapGlyph(ctx: CanvasRenderingContext2D, kind: SnapKind, x: number, y: number) {
  ctx.beginPath();
  switch (kind) {
    case "end":
      ctx.rect(x - 4.5, y - 4.5, 9, 9);
      break;
    case "online":
      ctx.moveTo(x, y - 5.5);
      ctx.lineTo(x + 5.5, y);
      ctx.lineTo(x, y + 5.5);
      ctx.lineTo(x - 5.5, y);
      ctx.closePath();
      break;
    case "cross":
      ctx.moveTo(x - 4.5, y - 4.5);
      ctx.lineTo(x + 4.5, y + 4.5);
      ctx.moveTo(x + 4.5, y - 4.5);
      ctx.lineTo(x - 4.5, y + 4.5);
      break;
    case "pin":
      ctx.arc(x, y, 4.5, 0, Math.PI * 2);
      break;
    case "track":
      ctx.moveTo(x - 5, y);
      ctx.lineTo(x + 5, y);
      ctx.moveTo(x, y - 5);
      ctx.lineTo(x, y + 5);
      break;
    case "insert":
      // insertion point of a symbol: cross in a small circle
      ctx.arc(x, y, 3.5, 0, Math.PI * 2);
      ctx.moveTo(x - 7, y);
      ctx.lineTo(x + 7, y);
      ctx.moveTo(x, y - 7);
      ctx.lineTo(x, y + 7);
      break;
    case "grid":
      ctx.moveTo(x - 2.5, y);
      ctx.lineTo(x + 2.5, y);
      ctx.moveTo(x, y - 2.5);
      ctx.lineTo(x, y + 2.5);
      break;
    default:
      return;
  }
  ctx.stroke();
}

/** Crosshair at the snap point: small (12 px arms) or across the whole view; a gap stays in the middle for the snap mark. */
function drawCrosshair(c: SheetController, ctx: CanvasRenderingContext2D, x: number, y: number) {
  const gap = 7;
  // on whole device pixels: thin and sharp
  const px = crispPx(x, c.dpr);
  const py = crispPx(y, c.dpr);
  const full = c.crosshair === "ganz";
  const arm = crosshairArm(full, c.vw, c.vh, gap);
  ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
  ctx.strokeStyle = c.theme.label;
  ctx.globalAlpha = full ? 0.5 : 0.9;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(px - arm, py);
  ctx.lineTo(px - gap, py);
  ctx.moveTo(px + gap, py);
  ctx.lineTo(px + arm, py);
  ctx.moveTo(px, py - arm);
  ctx.lineTo(px, py - gap);
  ctx.moveTo(px, py + gap);
  ctx.lineTo(px, py + arm);
  ctx.stroke();
  ctx.globalAlpha = 1;
}

/** Offset of the running action in sheet units (wire: start to pointer; move: the drag). */
const offsetOf = (c: SheetController) => deltaOf(c.drag && c.dragPage >= 0 ? c.drag.d : null, c.preview, c.tool);

/** Label at the pointer: kind of the snap point, hint of the core, offset. Small, without a frame, fades out when moving fast. */
function drawReadout(c: SheetController, ctx: CanvasRenderingContext2D, x: number, y: number, lines: ReadoutLine[]) {
  const shown = lines.filter((l) => l.a > READOUT_MIN_ALPHA);
  if (!shown.length) return;
  ctx.font = MONO;
  ctx.textBaseline = "alphabetic";
  let w = 0;
  for (const l of shown) w = Math.max(w, ctx.measureText(l.t).width);
  w = readoutBoxWidth(w);
  const h = readoutBoxHeight(shown.length);
  const bx = readoutOrigin(x, w, c.vw);
  const by = readoutOrigin(y, h, c.vh);
  const top = Math.max(...shown.map((l) => l.a));
  ctx.globalAlpha = 0.92 * top;
  ctx.fillStyle = c.theme.hintBg;
  ctx.fillRect(Math.round(bx), Math.round(by), w, h);
  ctx.fillStyle = c.theme.hintFg;
  shown.forEach((l, i) => {
    ctx.globalAlpha = l.a;
    ctx.fillText(l.t, Math.round(bx) + 6, Math.round(by) + 14 + i * 15);
  });
  ctx.globalAlpha = 1;
}

/**
 * Snap mark and crosshair, without smoothing, exactly where the core snaps (gliding would look like lag behind the pointer),
 * and the readout next to the pointer: snap kind and hints with a snap point, the offset of a move, or the hover info.
 */
export function drawPointer(c: SheetController, paint: Paint, crossOn: boolean, hoverA: number) {
  const ctx = c.octx;
  let crossDone = false;
  const snapBranch = !!c.snapPt && c.overlayPage >= 0 && c.tool !== "select";
  if (snapBranch && c.snapPt) {
    const sp = c.snapPt;
    c.snapShown = { page: c.overlayPage, x: sp[0], y: sp[1] };
    const info = c.snapInfo();
    paint(c.overlayPage, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      const x = cam.ox + sp[0] * cam.zoom;
      const y = cam.oy + (cam.paperH - sp[1]) * cam.zoom;
      if (crossOn && c.overPage === c.overlayPage) {
        drawCrosshair(c, ctx, x, y);
        crossDone = true;
      }
      ctx.strokeStyle = c.theme.snap;
      ctx.lineWidth = 1.5;
      glowOn(c, c.theme.snap);
      snapGlyph(ctx, info?.kind ?? "free", x, y);
      glowOff(c);
      drawReadout(c, ctx, x, y, snapReadoutLines(c.offSheet, c.tool, info?.label ?? "", c.hint, offsetOf(c), c.labelA));
    });
  } else {
    c.snapShown = null;
    // tool without a snap point (or no answer yet): the crosshair is at the pointer
    if (crossOn && c.ptrPx) drawCrosshair(c, ctx, c.ptrPx.x, c.ptrPx.y);
    // moving in the select tool: the offset is next to the pointer
    const d = c.drag && c.dragPage >= 0 && c.ptrPx ? offsetOf(c) : null;
    if (d && c.ptrPx && (d[0] !== 0 || d[1] !== 0)) {
      const px = c.ptrPx;
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      drawReadout(c, ctx, px.x, px.y, [c.offSheet ? { t: OFF_SHEET, a: 1 } : { t: deltaText(d), a: fadeAlpha(c.labelA) }]);
    } else if (c.hoverText && c.ptrPx && c.tool === "select" && !c.sim.active && !c.drag && hoverA > 0.02) {
      // hover: one line about the object under the pointer (wire: length; device: designation, occupied pins)
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      drawReadout(c, ctx, c.ptrPx.x, c.ptrPx.y, [{ t: c.hoverText, a: hoverA * fadeAlpha(c.labelA) }]);
    }
  }
  // pointer over another sheet than the one of the last answer (or sheet not loaded yet): crosshair at the pointer, the system pointer is off
  if (snapBranch && crossOn && !crossDone && c.ptrPx) drawCrosshair(c, ctx, c.ptrPx.x, c.ptrPx.y);
}
