// Selection feedback in the overlay: selection, hover, grips, a running drag, the rubber band, the AI proposal and the
// jump-target frame.

import type { DragOut } from "../ipc";
import type { SheetController } from "./controller";
import type { Item } from "./decode";
import { drawHoverMarks } from "./overlayMarks";
import { cornerArm, dragLines, flashDone, flashProgress, hoverWithoutSelection } from "./overlayLogic";
import type { Paint } from "./overlayPaint";
import { drawItems, type Cam } from "./render";

/** Selection: clear and sharp, the objects in the selection colour, without glow or blur (handles: `drawGrips`). */
export function drawSelected(c: SheetController, items: Item[], cam: Cam, only: Set<number>, offset?: [number, number]) {
  drawItems(c.octx, items, cam, { only, tint: c.theme.sel, offset });
}

/**
 * Grips of the selection (from the core): frame corners of the selected devices as angles, pins as small squares; and the
 * handles of the selected wires (ends and bends hollow, middles filled). The handle under the pointer is filled and bigger.
 * All set on whole pixels, no fading.
 */
export function drawGrips(c: SheetController, paint: Paint) {
  if (c.selPage < 0 || c.drag || c.tool !== "select" || (!c.grips.length && !c.handles.length)) return;
  const ctx = c.octx;
  paint(c.selPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.setLineDash([]);
    const X = (v: number) => Math.round(cam.ox + v * cam.zoom) + 0.5;
    const Y = (v: number) => Math.round(cam.oy + (cam.paperH - v) * cam.zoom) + 0.5;
    // frame corners: four points each (bottom left, bottom right, top right, top left), angles pointing inward, 4 px apart
    ctx.strokeStyle = c.theme.sel;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    const corners = c.grips.filter((g) => g[1] === 1);
    for (let k = 0; k + 3 < corners.length; k += 4) {
      const [x0, x1] = [X(corners[k][0][0]) - 4, X(corners[k + 1][0][0]) + 4];
      const [y0, y1] = [Y(corners[k][0][1]) + 4, Y(corners[k + 2][0][1]) - 4];
      const a = cornerArm(x0, x1, y0, y1);
      for (const [x, y, dx, dy] of [[x0, y0, 1, -1], [x1, y0, -1, -1], [x1, y1, -1, 1], [x0, y1, 1, 1]]) {
        ctx.moveTo(x + dx * a, y);
        ctx.lineTo(x, y);
        ctx.lineTo(x, y + dy * a);
      }
    }
    ctx.stroke();
    // pins of the selected devices: small squares in the selection colour with an edge in paper colour
    ctx.lineWidth = 1;
    for (const [p, kind] of c.grips) {
      if (kind !== 0) continue;
      const x = X(p[0]) - 0.5;
      const y = Y(p[1]) - 0.5;
      ctx.fillStyle = c.theme.sel;
      ctx.fillRect(x - 3, y - 3, 6, 6);
      ctx.strokeStyle = c.look.paper;
      ctx.strokeRect(x - 3.5, y - 3.5, 7, 7);
    }
    // handles of the selected wires: ends and bends hollow squares, piece middles filled
    ctx.lineWidth = 1.5;
    for (const [p, kind] of c.handles) {
      const x = X(p[0]) - 0.5;
      const y = Y(p[1]) - 0.5;
      ctx.fillStyle = kind === 0 ? c.look.paper : c.theme.sel;
      ctx.strokeStyle = c.theme.sel;
      ctx.fillRect(x - 4, y - 4, 8, 8);
      ctx.strokeRect(x - 4, y - 4, 8, 8);
    }
    // the handle under the pointer: filled in the snap colour, bigger
    if (c.gripHover) {
      const x = X(c.gripHover[0]) - 0.5;
      const y = Y(c.gripHover[1]) - 0.5;
      ctx.fillStyle = c.theme.snap;
      ctx.fillRect(x - 5.5, y - 5.5, 11, 11);
    }
  });
}

/** A running drag: the moved objects (or the changed wire pieces) in the selection colour, the dots of new junctions. */
export function drawDrag(c: SheetController, paint: Paint, dr: DragOut, selTint: string) {
  const ctx = c.octx;
  paint(c.dragPage, (items, cam) => {
    if (!dr.wire) drawItems(c.octx, items, cam, { only: c.selection, tint: selTint, offset: dr.d });
    drawItems(ctx, dragLines(items, dr), cam, { tint: selTint });
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.fillStyle = selTint;
    for (const [, p] of dr.dots) {
      ctx.beginPath();
      ctx.arc(cam.ox + p[0] * cam.zoom, cam.oy + (cam.paperH - p[1]) * cam.zoom, Math.max(2, 1.6 * cam.zoom), 0, Math.PI * 2);
      ctx.fill();
    }
  });
  // after the drag the selection stands there in full (no fading in again), the hover starts anew
  c.hoverFade.clear();
  c.selFade.clear();
}

/**
 * Selection and hover: immediate and clear, without fading in and out (soft transitions irritate). The hover traces the
 * object under the pointer, but not over the selection (which keeps its colour). Returns the opacity of the hover info.
 */
export function drawSelectionAndHover(c: SheetController, paint: Paint): number {
  const ctx = c.octx;
  c.selFade.clear();
  c.hoverFade.clear();
  if (c.selection.size && c.selPage >= 0) paint(c.selPage, (items, cam) => drawSelected(c, items, cam, c.selection));
  if (c.hover.size && c.hoverPage >= 0) {
    const only = hoverWithoutSelection(c.hover, c.selection, c.hoverPage === c.selPage);
    if (only.size) paint(c.hoverPage, (items, cam) => drawItems(ctx, items, cam, { only, tint: c.theme.hover }));
  }
  // ends of the wire and pins of the device under the pointer
  // also without an object (title block field, locked object, handle): the info line stands there in full
  const hoverA = c.hover.size || c.hoverText ? 1 : 0;
  drawHoverMarks(c, paint, hoverA);
  return hoverA;
}

/** Proposal of the AI: new objects in the AI colour on top of the sheet. */
export function drawProposal(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.proposal) {
    const pr = c.proposal;
    paint(pr.page, (items, cam) => drawItems(ctx, items, cam, { only: pr.ids, tint: c.theme.ai }));
  }
}

/** Rubber band (AutoCAD): drawn left to right it takes only what it encloses, dashed right to left everything it touches. */
export function drawRubber(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.rubber && c.overlayPage >= 0) {
    const [r, crossing] = c.rubber;
    paint(c.overlayPage, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      const x0 = cam.ox + Math.min(r[0], r[2]) * cam.zoom;
      const x1 = cam.ox + Math.max(r[0], r[2]) * cam.zoom;
      const y0 = cam.oy + (cam.paperH - Math.max(r[1], r[3])) * cam.zoom;
      const y1 = cam.oy + (cam.paperH - Math.min(r[1], r[3])) * cam.zoom;
      ctx.fillStyle = c.theme.hoverFill;
      ctx.fillRect(x0, y0, x1 - x0, y1 - y0);
      ctx.strokeStyle = c.theme.sel;
      ctx.lineWidth = 1;
      ctx.setLineDash(crossing ? [5, 4] : []);
      ctx.strokeRect(x0 + 0.5, y0 + 0.5, x1 - x0, y1 - y0);
      ctx.setLineDash([]);
    });
  }
}

/** Array tool: the copies of the selection in the step. */
export function drawArrayCopies(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.arrayPlan && c.selection.size && c.selPage >= 0 && c.tool === "array") {
    const [step, n] = c.arrayPlan;
    paint(c.selPage, (items, cam) => {
      for (let k = 1; k <= n; k++) drawItems(ctx, items, cam, { only: c.selection, tint: c.theme.ai, offset: [step[0] * k, step[1] * k] });
    });
  }
}

/** Title block field under the pointer: sharp frame in the hover colour (a click opens the entry). */
export function drawFormField(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.formField && c.hoverPage >= 0 && c.tool === "select" && !c.drag) {
    const f = c.formField.rect;
    paint(c.hoverPage, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.setLineDash([]);
      const x0 = Math.round(cam.ox + f[0] * cam.zoom) - 2.5;
      const x1 = Math.round(cam.ox + f[2] * cam.zoom) + 2.5;
      const y0 = Math.round(cam.oy + (cam.paperH - f[3]) * cam.zoom) - 2.5;
      const y1 = Math.round(cam.oy + (cam.paperH - f[1]) * cam.zoom) + 2.5;
      ctx.fillStyle = c.theme.hover;
      ctx.globalAlpha = 0.12;
      ctx.fillRect(x0, y0, x1 - x0, y1 - y0);
      ctx.globalAlpha = 1;
      ctx.strokeStyle = c.theme.sel;
      ctx.lineWidth = 1.5;
      ctx.strokeRect(x0, y0, x1 - x0, y1 - y0);
    });
  }
}

/** Marks of the multi-wire tool. */
export function drawMultiMarks(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.marks.length && c.overlayPage >= 0 && c.tool === "multi") {
    paint(c.overlayPage, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.sel;
      ctx.lineWidth = 1.5;
      for (const m of c.marks) ctx.strokeRect(cam.ox + m[0] * cam.zoom - 5, cam.oy + (cam.paperH - m[1]) * cam.zoom - 5, 10, 10);
    });
  }
}

/** Jump target: a frame that fades out in 1.2 s (starts as soon as the sheet can be drawn). */
export function drawFlash(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.flash) {
    const f = c.flash;
    const now = performance.now();
    if (f.t0 < 0 && c.pages.find((q) => q.info.num === f.page)?.data) f.t0 = now;
    const e = flashProgress(f.t0, now);
    if (flashDone(e, f.t0, f.born, now)) c.flash = null;
    else {
      if (f.t0 >= 0)
        paint(f.page, (_items, cam) => {
          ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
          const x0 = cam.ox + f.rect[0] * cam.zoom, x1 = cam.ox + f.rect[2] * cam.zoom;
          const y0 = cam.oy + (cam.paperH - f.rect[3]) * cam.zoom, y1 = cam.oy + (cam.paperH - f.rect[1]) * cam.zoom;
          const grow = 10 * (1 - e);
          ctx.strokeStyle = c.theme.sel;
          ctx.globalAlpha = 1 - e;
          ctx.lineWidth = 2.5;
          ctx.strokeRect(x0 - grow, y0 - grow, x1 - x0 + 2 * grow, y1 - y0 + 2 * grow);
          ctx.globalAlpha = 1;
        });
      c.overDirty = true;
      c.kick();
    }
  }
}
