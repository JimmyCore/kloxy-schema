// Eingabe der Blattansicht: Zeiger, Mausrad und Rechtsklick auf der Overlay-Ebene sowie die Antwort des Kerns auf eine Eingabe.

import type { InputEv, InputOut } from "../ipc";
import { settingsIpc } from "../settings/ipc";
import type { SheetController } from "./controller";
import { clamp, reducedMotion } from "./motion";

/** Rad-Rasten (grosse Schritte) zoomen und scrollen mit Annäherung, feine Schritte (Touchpad) sofort */
const NOTCH = 30;
/** Zoom je Pixel Raddelta: eine Raste (100) = Faktor 1,16 */
const WHEEL_ZOOM = 0.0015;
/** Zwicken am Touchpad meldet kleine Deltas mit Strg; hier feiner als ein Mausrad */
const PINCH_ZOOM = 0.006;

/** Hängt die Zeigerereignisse an die Overlay-Ebene. */
export function attachPointer(c: SheetController) {
  const over = c.over;
  // `pointerrawupdate` kommt sofort bei jeder Bewegung der Maus, nicht erst zum nächsten Bild: die Anfrage an den Kern startet früher
  // und die Antwort liegt zum Zeichnen bereit. `pointermove` gilt weiter (Touch, Stift, Skripte); der Ort, den `pointerrawupdate`
  // schon gemeldet hat, geht nicht noch einmal an den Kern.
  const raw = "onpointerrawupdate" in over;
  const onMove = (e: PointerEvent, fromRaw: boolean) => {
    if (!fromRaw && raw && c.lastClient && c.lastClient.x === e.clientX && c.lastClient.y === e.clientY && e.pointerType === "mouse") return;
    c.inside = true;
    // der letzte zusammengefasste Punkt zählt (Chromium liefert ohnehin eines je Bild, Mäuse mit 1000 Hz stecken darin)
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
    // mittlere Taste: Ansicht verschieben (wie AutoCAD), mit leichtem Auslaufen beim Loslassen
    if (e.button === 1) {
      e.preventDefault();
      startPan(c, e);
      return;
    }
    if (e.button === 2) {
      // im Auswahl-Werkzeug öffnet das `contextmenu`-Ereignis das Menü; ein laufendes Ziehen bricht der Rechtsklick ab
      if (c.tool === "select" && !c.sim.active && c.downPage < 0 && !c.rubber && !c.drag) return;
      if (c.tool === "shape") c.finish();
      else c.cancel();
      return;
    }
    // Maus-Seitentasten: Verlauf zurück und vor (wie Alt+←/→)
    if (e.button === 3 || e.button === 4) {
      e.preventDefault();
      c.onNavButton(e.button === 3);
      return;
    }
    if (e.button !== 0) return;
    // Schema eingeschaltet: Klick bedient ein Gerät oder wählt ein Potential (Alt erzwingt den Kontakt)
    if (c.sim.active) {
      simClick(c, e);
      return;
    }
    // Strg+Klick im Auswahl-Werkzeug folgt dem Verweis des Geräts (sonst wie ein gewöhnlicher Klick)
    if (e.ctrlKey && c.tool === "select") {
      handlePointer(c, "follow", e);
      return;
    }
    over.setPointerCapture(e.pointerId);
    handlePointer(c, "down", e);
  });
  // bei eingeschaltetem Schema bedient nur der Klick (pointerdown); Doppelklick und Loslassen erreichen das Werkzeug nicht
  over.addEventListener("dblclick", (e) => {
    if (!c.sim.active) handlePointer(c, "double", e);
  });
  over.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    if (c.tool === "select" && !c.sim.active) void openContext(c, e);
  });
  // der Browser springt bei den Seitentasten sonst in seinem eigenen Verlauf
  over.addEventListener("mouseup", (e) => (e.button === 3 || e.button === 4) && e.preventDefault());
  over.addEventListener("auxclick", (e) => (e.button === 1 || e.button === 3 || e.button === 4) && e.preventDefault());
  over.addEventListener("pointerup", (e) => {
    if (e.button === 1) return endPan(c, e);
    if (e.button === 0 && !c.sim.active) handlePointer(c, "up", e);
  });
  over.addEventListener("pointercancel", (e) => endPan(c, e));
  // Mitteltaste: der Browser startet sonst das Autoscrollen
  over.addEventListener("mousedown", (e) => e.button === 1 && e.preventDefault());
  over.addEventListener("pointerleave", () => {
    c.inside = false;
    c.overPage = -1;
    clearDwell(c);
    // das Fadenkreuz geht mit dem Zeiger; der Windows-Zeiger kommt wieder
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
  // Zeilen und Seiten in Pixel umrechnen
  const unit = e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? c.vh : 1;
  const dx = e.deltaX * unit;
  const dy = e.deltaY * unit;
  if (e.ctrlKey) {
    // Strg+Rad zoomt zum Zeiger; Rasten gleiten, das Zwicken am Touchpad wirkt direkt
    if (Math.abs(dy) >= NOTCH) c.zoomBy(Math.exp(-clamp(dy, -150, 150) * WHEEL_ZOOM), { x: ax, y: ay });
    else c.pinchZoom(Math.exp(-dy * PINCH_ZOOM), { x: ax, y: ay });
  } else if (c.pageScroll) {
    // blattweise: ein Rasten (oder eine Wischbewegung) geht ein Blatt weiter; das Nachlaufen des Rads zählt nicht mit
    const now = performance.now();
    if (now - c.pageWheel.t < 320) return;
    c.pageWheel.acc += dy;
    if (Math.abs(c.pageWheel.acc) >= 30) {
      c.stepPage(c.pageWheel.acc > 0 ? 1 : -1);
      c.pageWheel = { acc: 0, t: now };
    }
  } else {
    // Umschalt+Rad geht seitwärts (nur bei Blättern, die breiter sind als die Ansicht)
    const sideways = e.shiftKey && dx === 0;
    const mx = sideways ? dy : dx;
    const my = sideways ? 0 : dy;
    // grosse Schritte, die vereinzelt kommen, sind Rad-Rasten und gleiten; ein dichter Strom (Touchpad, Auslauf) wirkt direkt
    const gap = e.timeStamp - c.wheelT;
    c.wheelT = e.timeStamp;
    c.scrollBy(mx, my, Math.max(Math.abs(mx), Math.abs(my)) >= NOTCH && gap > 22);
    c.onChange();
  }
}

// ---------- Verschieben mit der mittleren Taste ----------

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
    // schon freigegeben
  }
  // Auslaufen nur, wenn die Hand noch in Bewegung war (letzte Probe jünger als 70 ms) und der Nutzer keine Bewegung abgeschaltet hat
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

/** Zeiger ruht (Zeichenwerkzeug mit Spur): nach `DWELL_MS` meldet die Oberfläche die Stelle, der Kern erwirbt den Punkt darunter. */
const DWELL_MS = 300;

function clearDwell(c: SheetController) {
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

/**
 * Alt gehalten = Fang aus. Der Zustand folgt den Tasten (auch ohne Mausbewegung wird die Stelle neu gemeldet, damit Fangpunkt
 * und Marke sofort umschalten); über dem Blatt in einem Zeichenwerkzeug löst ein einzelnes Alt keine Menüleiste aus.
 */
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
      // auch im Auswahl-Werkzeug (Alt beim Ziehen = freier Versatz): ein einzelnes Alt soll nie die Menüleiste des Fensters fokussieren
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

/** Nach dem Zoomen oder Verschieben: dieselbe Zeigerstelle noch einmal melden, damit Hover und Vorschau zum neuen Bild passen. */
export function repeatPointer(c: SheetController) {
  if (!c.inside || !c.lastClient || c.downPage >= 0 || c.panning || c.sim.active) return;
  dispatch(c, "move", c.lastClient.x, c.lastClient.y, false, performance.now(), c.altDown);
}

/**
 * Ein Klick von aussen (Ziehen eines Symbols aus dem Symbol-Wähler aufs Blatt): „down“ und „up“ an der Fensterstelle, als hätte man dort
 * geklickt. `true`, wenn die Stelle über einem Blatt liegt.
 */
export function clickAt(c: SheetController, clientX: number, clientY: number, alt = false): boolean {
  const r = c.over.getBoundingClientRect();
  if (clientX < r.left || clientX > r.right || clientY < r.top || clientY > r.bottom || !c.pageAt(clientX - r.left, clientY - r.top)) return false;
  // über dem Blatt, aber unter einer Leiste oder einem Fenster (Loslassen darauf): nicht setzen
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
    // Geschwindigkeit des Zeigers (px/ms, geglättet): schnelle Bewegung blendet die Beschriftungen am Zeiger aus
    const q = c.ptrPx;
    if (q && stamp > q.t) c.ptrSpeed = c.ptrSpeed * 0.6 + (Math.hypot(x - q.x, y - q.y) / (stamp - q.t)) * 0.4;
    c.ptrPx = { x, y, t: stamp };
    c.ptrT = performance.now();
    // das Zeigerereignis sagt, ob Alt gehalten ist (gilt auch, wenn das Tastenereignis fehlte)
    c.altDown = alt;
    // das Fadenkreuz folgt dem Zeiger schon vor der Antwort des Kerns (Bild neu, auch wenn die Antwort noch aussteht)
    if (c.tool !== "select" && c.crosshair !== "aus") {
      c.overDirty = true;
      c.kick();
    }
  }
  // bei gedrückter Taste immer in Koordinaten des Blatts, auf dem das Ziehen begann
  let page = c.downPage;
  if (page < 0) page = c.pageAt(x, y)?.num ?? -1;
  c.overPage = page;
  if (page < 0) {
    c.reportPointer(null);
    // neben jeder Seite: keine Vorschau, die gesperrt wäre; der Zeiger sagt «kein Platz» (siehe `updateCursor`)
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

/** Rechtsklick: der Kern wählt, was unter dem Zeiger liegt, und nennt die Einträge des Menüs. */
async function openContext(c: SheetController, e: MouseEvent) {
  const r = c.over.getBoundingClientRect();
  const at = c.pageAt(e.clientX - r.left, e.clientY - r.top);
  c.lastClient = { x: e.clientX, y: e.clientY };
  if (!at) return;
  try {
    const m = await settingsIpc.context(at.num, at.x, at.y, 5 / c.zoom);
    c.selection = new Set(m.selection);
    c.selPage = m.page;
    c.hover.clear();
    c.overDirty = true;
    c.kick();
    c.onSelection(c.selection.size, m.page);
    c.onContext(m, { x: e.clientX, y: e.clientY });
  } catch {
    // ohne Antwort des Kerns gibt es kein Menü
  }
}

/** Klick bei eingeschaltetem Schema: Blatt und Blattpunkt unter dem Zeiger an die Oberfläche melden. */
function simClick(c: SheetController, e: MouseEvent) {
  const r = c.over.getBoundingClientRect();
  const at = c.pageAt(e.clientX - r.left, e.clientY - r.top);
  if (at) c.onSimClick(at.num, at.x, at.y, 5 / c.zoom, e.altKey);
}

/** Antwort des Kerns auf eine Eingabe übernehmen (Auswahl, Vorschau, Ziehen, Änderungen). */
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
  // Zeiger im Auswahl-Werkzeug: zeigt, was ein Klick täte (ziehen, Griff packen, gesperrt)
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
  // Änderung (Verschieben, Leitung, Punkt): neuen Stand des Blatts holen, die Vorschau erst danach löschen
  if (out.committed != null) {
    c.noteGen([out.page], out.committed);
    const p = c.pages.find((q) => q.info.num === out.page);
    if (p) {
      p.info = { ...p.info, gen: out.committed };
      await c.load(out.page, true);
    }
    c.onRefreshed([out.page], out.committed);
    // was der Nachlauf danach nachführt (Verweise, Beschriftung im Prinzip), meldet der Kern mit dem Ereignis „follow“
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
