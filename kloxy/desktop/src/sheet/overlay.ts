// Overlay layer: hover, selection, drag, previews, pointer of the agents. The order of the layers is part of the look.
// The layers bound to the sheet (grid, locks, simulation, revision ...) are in `overlayLayers.ts`, the rest in
// overlaySelection.ts, overlayGuides.ts, overlayPlace.ts, overlayCursor.ts and overlayAgents.ts.

import type { SheetController } from "./controller";
import { drawAgents } from "./overlayAgents";
import { drawPointer } from "./overlayCursor";
import { drawGuides, drawTracks, drawWirePreview } from "./overlayGuides";
import { drawAcquired, drawAreaBox, drawColumns, drawGrid, drawLineMarks, drawLocalGrid, drawLocks, drawLoose, drawPins, drawRevMarks, drawSim, makePaint } from "./overlayLayers";
import { calmTarget, POINTER_LIVE_MS } from "./overlayLogic";
import { drawAutoLinks, drawPlaceTool } from "./overlayPlace";
import { drawArrayCopies, drawDrag, drawFlash, drawFormField, drawGrips, drawMultiMarks, drawProposal, drawRubber, drawSelectionAndHover } from "./overlaySelection";
import { approach, reducedMotion } from "./motion";
import { pushCapped } from "./types";

/** Redraws the overlay (called from `SheetController.drawOverlay`). */
export function drawOverlay(c: SheetController) {
  c.overDirty = false;
  const t = performance.now();
  // fades run by time (dt), not by the number of frames; instantly with reduced motion
  const instant = reducedMotion();
  const dt = c.fx.tick(t);
  let fx = false;
  const ctx = c.octx;
  let hoverA = 0;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, c.over.width, c.over.height);
  const slots = c.layout();
  const paint = makePaint(c, slots);
  drawGrid(c, slots);
  drawColumns(c, slots);
  drawLocks(c, slots, paint);
  drawLoose(c, slots, paint);
  drawPins(c, slots, paint);
  drawSim(c, slots, paint);
  drawRevMarks(c, slots, paint);
  drawAreaBox(c, paint);
  // when the preview reaches over the page it is in the warning colour: releasing or clicking would be rejected
  const selTint = c.offSheet ? c.theme.danger : c.theme.sel;
  const pvTint = c.offSheet ? c.theme.danger : c.theme.preview;
  if (c.drag && c.dragPage >= 0) drawDrag(c, paint, c.drag, selTint);
  else hoverA = drawSelectionAndHover(c, paint);
  drawProposal(c, paint);
  drawRubber(c, paint);
  // wire preview and snap point
  drawWirePreview(c, paint, pvTint);
  // marks of the wire preview: start, junctions, end at a pin, crossings
  drawLineMarks(c, paint);
  drawArrayCopies(c, paint);
  // grips of the selection and handles of the selected wires
  drawGrips(c, paint);
  drawFormField(c, paint);
  drawMultiMarks(c, paint);
  drawPlaceTool(c, paint);
  if (c.autoLinks.length && c.autoPage >= 0) paint(c.autoPage, (_items, cam) => drawAutoLinks(c, cam, c.autoLinks));
  drawTracks(c, paint);
  drawGuides(c, paint);
  // grid at the pointer (only with the grid off) and acquired tracking points
  drawLocalGrid(c, paint);
  drawAcquired(c, paint);
  // pointer calm or fast: labels fade out when moving fast and back in when calm
  const calmGoal = calmTarget(t, c.ptrT, c.ptrSpeed);
  c.labelA = instant ? calmGoal : approach(c.labelA, calmGoal, dt, 55);
  if (Math.abs(c.labelA - calmGoal) > 0.01) fx = true;
  else c.labelA = calmGoal;
  if (t - c.ptrT < POINTER_LIVE_MS) fx = true;
  drawPointer(c, paint, c.crosshairShown(t), hoverA);
  c.updateCursor(t);
  drawFlash(c, paint);
  drawAgents(c, slots);
  const done = performance.now();
  pushCapped(c.metrics.overlayMs, done - t);
  // time from the pointer event to the overlay with the answer of the core
  if (c.pendingStamp) {
    c.perf.pointer.push(done - c.pendingStamp);
    c.pendingStamp = 0;
  }
  if (fx) {
    c.overDirty = true;
    c.kick();
  } else c.fx.reset();
}
