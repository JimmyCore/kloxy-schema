// Sheet events and input replies from the core.

import { drawingQueue } from "./inputQueue";
import type { InputEv, InputOut } from "../ipc";
import { settingsIpc } from "../settings/ipc";
import type { SheetController } from "./controller";
import { clamp, reducedMotion } from "./motion";

// Smooth wheel notches, apply touchpad deltas directly.
const NOTCH = 30;
// Zoom factor per pixel, 1.16 per notch.
const WHEEL_ZOOM = 0.0015;
// Touchpad pinches send small Ctrl deltas.
const PINCH_ZOOM = 0.006;

// Listen on the overlay canvas.
export function attachPointer(c: SheetController) {
  const over = c.over;
  // Raw mouse updates let the core start before the next frame.
  // Keep pointermove for pens and touch, and suppress duplicate mouse positions.
  const raw = "onpointerrawupdate" in over;
  const onMove = (e: PointerEvent, fromRaw: boolean) => {
    if (!fromRaw && raw && c.lastClient && c.lastClient.x === e.clientX && c.lastClient.y === e.clientY && e.pointerType === "mouse") return;
    c.inside = true;
    // Use the last coalesced sample.
    const co = !fromRaw ? e.getCoalescedEvents?.() : undefined;
    handlePointer(c, "move", co && co.length ? co[co.length - 1] : e, e.timeStamp);
  };
  over.addEventListener("pointermove", (e) => {
    if (c.pan) return movePan(c, e);
    onMove(e, false);
  });
  if (raw) {
    over.addEventListener("pointerrawupdate", (ev) => {
      const e = ev as PointerEvent;
      if (!c.pan && e.pointerType === "mouse") onMove(e, true);
    });
  }
  over.addEventListener("pointerenter", () => (c.inside = true));
  attachAlt(c);
  over.addEventListener("pointerdown", (e) => {
    // Pan with the middle button and coast on release.
    if (e.button === 1) {
      e.preventDefault();
      startPan(c, e);
      return;
    }
    if (e.button === 2) {
      // A right click during a drag cancels it. Otherwise the select tool opens its menu on contextmenu.
      if (c.tool === "select" && !c.sim.active && c.downPage < 0 && !c.rubber && !c.drag) return;
      if (c.tool === "shape") c.finish();
      else c.cancel();
      return;
    }
    // Navigate with the side buttons.
    if (e.button === 3 || e.button === 4) {
      e.preventDefault();
      c.onNavButton(e.button === 3);
      return;
    }
    if (e.button !== 0) return;
    over.closest<HTMLElement>(".sheet-host")?.focus({ preventScroll: true });
    // In simulation, operate a device or select a potential.
    if (c.sim.active) {
      simClick(c, e);
      return;
    }
    // Ctrl+click follows a device reference.
    if (e.ctrlKey && c.tool === "select") {
      handlePointer(c, "follow", e);
      return;
    }
    over.setPointerCapture(e.pointerId);
    handlePointer(c, "down", e);
  });
  // Only pointerdown operates the simulation.
  over.addEventListener("dblclick", (e) => {
    if (!c.sim.active) handlePointer(c, "double", e);
  });
  over.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    if (c.tool === "select" && !c.sim.active) void openContext(c, e);
  });
  // Prevent browser history navigation.
  over.addEventListener("mouseup", (e) => (e.button === 3 || e.button === 4) && e.preventDefault());
  over.addEventListener("auxclick", (e) => (e.button === 1 || e.button === 3 || e.button === 4) && e.preventDefault());
  over.addEventListener("pointerup", (e) => {
    if (e.button === 1) return endPan(c, e);
    // Escape and pointer cancellation already ended the gesture.
    if (e.button === 0 && c.downPage >= 0 && !c.sim.active) handlePointer(c, "up", e);
  });
  over.addEventListener("pointercancel", (e) => {
    endPan(c, e);
    if (c.downPage >= 0) c.cancel();
  });
  // Prevent browser autoscroll.
  over.addEventListener("mousedown", (e) => e.button === 1 && e.preventDefault());
  over.addEventListener("pointerleave", () => {
    c.inside = false;
    c.overPage = -1;
    clearDwell(c);
    // Restore the native cursor when the pointer leaves.
    c.hover.clear();
    c.hoverMarks = [];
    c.hoverText = "";
    c.guides = [];
    c.overDirty = true;
    c.kick();
  });
  over.addEventListener("wheel", (e) => onWheel(c, e), { passive: false });
}

function onWheel(c: SheetController, e: WheelEvent) {
  e.preventDefault();
  const r = c.over.getBoundingClientRect();
  const ax = e.clientX - r.left;
  const ay = e.clientY - r.top;
  // Convert lines and pages to pixels.
  const unit = e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? c.vh : 1;
  const dx = e.deltaX * unit;
  const dy = e.deltaY * unit;
  if (e.ctrlKey) {
    // Zoom at the pointer.
    if (Math.abs(dy) >= NOTCH) c.zoomBy(Math.exp(-clamp(dy, -150, 150) * WHEEL_ZOOM), { x: ax, y: ay });
    else c.pinchZoom(Math.exp(-dy * PINCH_ZOOM), { x: ax, y: ay });
  } else if (c.pageScroll) {
    // Ignore wheel momentum in single-page mode.
    const now = performance.now();
    if (now - c.pageWheel.t < 320) return;
    c.pageWheel.acc += dy;
    if (Math.abs(c.pageWheel.acc) >= 30) {
      c.stepPage(c.pageWheel.acc > 0 ? 1 : -1);
      c.pageWheel = { acc: 0, t: now };
    }
  } else {
    // Shift+wheel scrolls horizontally.
    const sideways = e.shiftKey && dx === 0;
    const mx = sideways ? dy : dx;
    const my = sideways ? 0 : dy;
    // Smooth isolated wheel notches only.
    const gap = e.timeStamp - c.wheelT;
    c.wheelT = e.timeStamp;
    c.scrollBy(mx, my, Math.max(Math.abs(mx), Math.abs(my)) >= NOTCH && gap > 22);
    c.onChange();
  }
}

// Middle-button pan

function startPan(c: SheetController, e: PointerEvent) {
  c.cam.takeOver();
  c.over.setPointerCapture(e.pointerId);
  c.pan = { id: e.pointerId, x: e.clientX, y: e.clientY, cursor: c.over.style.cursor, s: [{ t: e.timeStamp, x: e.clientX, y: e.clientY }] };
  c.over.style.cursor = "grabbing";
}

function movePan(c: SheetController, e: PointerEvent) {
  const pan = c.pan;
  if (!pan || e.pointerId !== pan.id) return;
  const co = e.getCoalescedEvents?.();
  const last = co && co.length ? co[co.length - 1] : e;
  c.scrollX -= last.clientX - pan.x;
  c.scrollY -= last.clientY - pan.y;
  pan.x = last.clientX;
  pan.y = last.clientY;
  pan.s.push({ t: e.timeStamp, x: last.clientX, y: last.clientY });
  while (pan.s.length > 2 && e.timeStamp - pan.s[0].t > 100) pan.s.shift();
  c.clampScroll();
  c.dirty = true;
  c.overDirty = true;
  c.kick();
}

function endPan(c: SheetController, e: PointerEvent) {
  const pan = c.pan;
  if (!pan || e.pointerId !== pan.id) return;
  c.pan = null;
  c.over.style.cursor = pan.cursor;
  try {
    c.over.releasePointerCapture(e.pointerId);
  } catch {
    // Capture was already released.
  }
  // Coast only on a recent sample and when motion is allowed.
  const a = pan.s[0];
  const b = pan.s[pan.s.length - 1];
  const k = b.t > a.t ? 1 / (b.t - a.t) : 0;
  const vx = clamp(-(b.x - a.x) * k, -4, 4);
  const vy = clamp(-(b.y - a.y) * k, -4, 4);
  if (reducedMotion() || e.timeStamp - b.t > 70 || Math.hypot(vx, vy) < 0.35) {
    c.camSettled();
    return;
  }
  c.cam.inertia = { vx, vy };
  c.kick();
}

// After a short dwell, acquire the point under the pointer for tracking.
const DWELL_MS = 300;

export function clearDwell(c: SheetController) {
  if (c.dwellTimer) window.clearTimeout(c.dwellTimer);
  c.dwellTimer = 0;
}

function armDwell(c: SheetController, page: number, x: number, y: number) {
  clearDwell(c);
  if ((c.tool !== "line" && c.tool !== "shape" && c.tool !== "place") || c.downPage >= 0) return;
  c.dwellTimer = window.setTimeout(() => {
    c.dwellTimer = 0;
    if (!c.inside || (c.tool !== "line" && c.tool !== "shape" && c.tool !== "place") || c.downPage >= 0) return;
    void c.send({ kind: "dwell", page, x, y, tol: 5 / c.zoom, alt: c.altDown });
  }, DWELL_MS);
}

 // Alt suspends snapping even with a stationary pointer.
function attachAlt(c: SheetController) {
  if (c.altAttached) return;
  c.altAttached = true;
  const onKey = (e: KeyboardEvent) => {
    if (!c.over.isConnected) {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("keyup", onKey, true);
      window.removeEventListener("blur", onBlur);
      return;
    }
    if (e.key !== "Alt") return;
    const down = e.type === "keydown";
    if (down === c.altDown) return;
    c.altDown = down;
    if (c.inside) {
      // Keep Alt from focusing the menu while dragging.
      e.preventDefault();
      if (c.tool !== "select") {
        c.overDirty = true;
        c.kick();
        if (c.lastClient && c.downPage < 0) dispatch(c, "move", c.lastClient.x, c.lastClient.y, e.shiftKey, performance.now(), c.altDown);
      }
    }
  };
  const onBlur = () => {
    if (!c.altDown) return;
    c.altDown = false;
    c.overDirty = true;
    c.kick();
  };
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("keyup", onKey, true);
  window.addEventListener("blur", onBlur);
}

function handlePointer(c: SheetController, kind: "move" | "down" | "up" | "double" | "follow", e: MouseEvent, stamp?: number) {
  dispatch(c, kind, e.clientX, e.clientY, e.shiftKey, stamp ?? e.timeStamp, e.altKey, e.ctrlKey);
}

// Replay the pointer after zooming or panning to update hover and preview.
export function repeatPointer(c: SheetController) {
  if (!c.inside || !c.lastClient || c.downPage >= 0 || c.panning || c.sim.active) return;
  dispatch(c, "move", c.lastClient.x, c.lastClient.y, false, performance.now(), c.altDown);
}

 // Simulate a click when dropping a symbol from the picker onto the sheet.
export function clickAt(c: SheetController, clientX: number, clientY: number, alt = false): boolean {
  const r = c.over.getBoundingClientRect();
  if (clientX < r.left || clientX > r.right || clientY < r.top || clientY > r.bottom || !c.pageAt(clientX - r.left, clientY - r.top)) return false;
  // Ignore drops onto floating windows or toolbars.
  const top = document.elementFromPoint(clientX, clientY);
  if (top && top !== c.over) return false;
  dispatch(c, "down", clientX, clientY, false, performance.now(), alt);
  dispatch(c, "up", clientX, clientY, false, performance.now(), alt);
  return true;
}

function dispatch(c: SheetController, kind: "move" | "down" | "up" | "double" | "follow", clientX: number, clientY: number, shift: boolean, stamp: number, alt = false, ctrl = false) {
  const r = c.over.getBoundingClientRect();
  const x = clientX - r.left;
  const y = clientY - r.top;
  c.lastClient = { x: clientX, y: clientY };
  if (kind === "move") {
    // Smoothed speed in pixels per millisecond controls label visibility.
    const q = c.ptrPx;
    if (q && stamp > q.t) c.ptrSpeed = c.ptrSpeed * 0.6 + (Math.hypot(x - q.x, y - q.y) / (stamp - q.t)) * 0.4;
    c.ptrPx = { x, y, t: stamp };
    c.ptrT = performance.now();
    // Recover Alt state even if a key event was lost.
    c.altDown = alt;
    // Draw the crosshair before the core responds.
    if (c.tool !== "select" && c.crosshair !== "aus") {
      c.overDirty = true;
      c.kick();
    }
  }
  // Stay in the starting page coordinates during a drag.
  let page = c.downPage;
  if (page < 0) page = c.pageAt(x, y)?.num ?? -1;
  c.overPage = page;
  if (page < 0) {
    clearDwell(c);
    c.reportPointer(null);
    // No sheet under the pointer.
    c.offSheet = false;
    if (c.tool !== "select") {
      c.overDirty = true;
      c.kick();
    }
    if (kind === "move" && c.hover.size) {
      c.hover.clear();
      c.hoverMarks = [];
      c.hoverText = "";
      c.overDirty = true;
      c.kick();
    }
    return;
  }
  if (kind === "down") c.downPage = page;
  if (kind === "up") c.downPage = -1;
  const slot = c.layout().find((s) => s.num === page)!;
  const ph = c.pages.find((q) => q.info.num === page)!.info.paper[3];
  const px = (x - slot.left) / c.zoom;
  const py = ph - (y - (slot.top - c.scrollY)) / c.zoom;
  c.reportPointer({ page, x: px, y: py });
  if ((kind === "move" || kind === "down" || kind === "up") && c.tool === "select" && c.cabinet.handle(kind, page, px, py)) return;
  if (kind === "move") armDwell(c, page, px, py);
  else clearDwell(c);
  void c.send({ kind, page, x: px, y: py, tol: 5 / c.zoom, shift, alt, ctrl }, stamp);
}

// The core selects the target and supplies its actions.
async function openContext(c: SheetController, e: MouseEvent) {
  const r = c.over.getBoundingClientRect();
  const at = c.pageAt(e.clientX - r.left, e.clientY - r.top);
  c.lastClient = { x: e.clientX, y: e.clientY };
  if (!at) return;
  try {
    const tol = 5 / c.zoom;
    const m = await drawingQueue.run(() => settingsIpc.context(at.num, at.x, at.y, tol));
    c.selection = new Set(m.selection);
    c.selPage = m.page;
    c.hover.clear();
    c.overDirty = true;
    c.kick();
    c.onSelection(c.selection.size, m.page);
    c.onContext(m, { x: e.clientX, y: e.clientY });
  } catch {
    // No menu without a response.
  }
}

// Report a click in simulation mode.
function simClick(c: SheetController, e: MouseEvent) {
  const r = c.over.getBoundingClientRect();
  const at = c.pageAt(e.clientX - r.left, e.clientY - r.top);
  if (at) c.onSimClick(at.num, at.x, at.y, 5 / c.zoom, e.altKey);
}

// Apply the selection, preview and edits returned by the core.
export async function applyInput(c: SheetController, ev: InputEv, out: InputOut) {
  c.hover = new Set(out.hover);
  c.hoverPage = ev.page;
  c.selection = new Set(out.selection);
  c.selPage = out.sel_page ?? out.page;
  c.rubber = out.rubber;
  c.preview = out.preview;
  c.snapPt = out.snap;
  c.snapKind = out.snap ? out.snap_kind ?? null : null;
  c.placePlan = out.place_plan ?? null;
  c.feederPlan = out.feeder ?? null;
  if (c.placePlan) c.ensurePlaceGhost(c.placePlan);
  c.overlayPage = out.page;
  c.onSelection(c.selection.size, c.selPage);
  c.onKernel(out.message, out.flags);
  if (out.ask_text) c.onAskText();
  if (out.ask_field) c.onAskField();
  if (out.edit_text) c.onEditText(out.edit_text[0], out.edit_text[1]);
  if (out.goto) c.onGoto(out.goto);
  c.marks = out.marks ?? [];
  c.tracks = out.tracks ?? [];
  c.guides = out.guides ?? [];
  c.acquired = out.acquired ?? [];
  c.lineMarks = out.line_marks ?? [];
  c.hoverMarks = out.hover_marks ?? [];
  c.hoverText = out.hover_text ?? "";
  c.autoLinks = out.auto_links ?? [];
  c.autoPage = out.auto_page ?? -1;
  c.handles = out.handles ?? [];
  c.grips = out.grips ?? [];
  c.formField = out.field ?? null;
  if (out.open_cmd) c.onOpenCommand(out.open_cmd);
  if (out.edit_field) c.onEditField(out.edit_field, out.page);
  c.gripHover = out.grip_hover ?? null;
  // Show the operation available at the cursor.
  if (c.tool === "select") {
    const map: Record<string, string> = { move: "move", grip: "crosshair", "slide-x": "ew-resize", "slide-y": "ns-resize", link: "pointer", locked: "not-allowed" };
    c.setBaseCursor((out.cursor && map[out.cursor]) || "default");
  }
  c.arrayPlan = out.array ?? null;
  c.hint = out.hint ?? out.place_plan?.hint ?? "";
  c.offSheet = !!out.off_sheet;
  if (out.drag) {
    const key = out.drag.hidden.join(",");
    if (c.dragPage !== out.page || key !== c.hiddenKey) {
      c.dragPage = out.page;
      c.hiddenKey = key;
      c.dirty = true;
    }
    c.drag = out.drag;
  }
  // A committed wire no longer needs a ghost. Reload independently of the next input.
  if (out.committed != null) {
    c.noteGen([out.page], out.committed);
    const p = c.pages.find((q) => q.info.num === out.page);
    if (p) {
      p.info = { ...p.info, gen: out.committed };
      const reload = c.load(out.page, true).catch(error => {
        console.error("reload after edit", error);
        c.onKernel("Blatt konnte nach der Änderung nicht neu geladen werden.", null);
      });
      // Dragging hides the originals until their replacements have loaded.
      if (c.tool !== "line") await reload;
    }
    c.onRefreshed([out.page], out.committed);
    // Later changes from derived references arrive via follow.
    c.preview = [];
    c.onCommitted();
  }
  if (ev.kind === "up") {
    c.drag = null;
    c.dragPage = -1;
    c.hiddenKey = "";
    c.dirty = true;
  }
  c.overDirty = true;
  c.kick();
}
