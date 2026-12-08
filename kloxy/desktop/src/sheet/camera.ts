// Kamera der Blattansicht: sanfte Bewegung von Zoom und Verschieben. Die Werte `zoom`, `scrollX`, `scrollY` im Controller sind immer
// der gezeichnete Stand (der Zeiger rechnet damit); hier stehen nur die Ziele und der Schritt je Bild.
//
//   zoomGoal   Rad-Zoom: exponentielle Annäherung an ein Ziel, der Blattpunkt unter dem Zeiger bleibt in jedem Bild fest
//   zoomAnim   Kamerafahrt mit Zoom (Ganzes Blatt): feste Dauer, Easing, gleicher Bezugspunkt
//   glide      Rad-Rasten beim Scrollen: Annäherung an ein Ziel
//   scrollAnim Kamerafahrt ohne Zoom (zu Blatt springen): feste Dauer, Easing
//   inertia    Auslaufen nach dem Verschieben mit der mittleren Taste (kurz, dezent)
//
// Jede neue Eingabe des Nutzers übernimmt die Kamera (`takeOver`): laufende Fahrten brechen ab, der Stand bleibt wie gezeichnet.

import { approach, Clock, EASE, TAU } from "./motion";
import type { SheetController } from "./controller";
import type { Anchor } from "./types";

interface ZoomGoal {
  z: number;
  a: Anchor;
}
interface ZoomAnim {
  z0: number;
  z1: number;
  a: Anchor;
  t0: number;
  dur: number;
  ease: (t: number) => number;
}
interface ScrollAnim {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  t0: number;
  dur: number;
}

/** Ziel unter dieser Strecke (px) gilt als erreicht */
const SNAP_PX = 0.35;
/** unter dieser Geschwindigkeit (px/ms) endet das Auslaufen */
const STOP_V = 0.012;

export class CameraMotion {
  zoomGoal: ZoomGoal | null = null;
  zoomAnim: ZoomAnim | null = null;
  glide: { x: number; y: number } | null = null;
  scrollAnim: ScrollAnim | null = null;
  inertia: { vx: number; vy: number } | null = null;
  private clock = new Clock();

  get zoomBusy() {
    return !!(this.zoomGoal || this.zoomAnim);
  }
  /** eine Kamerafahrt mit fester Dauer läuft (Seitenwechsel über mehrere Blätter) */
  get flying() {
    return !!(this.scrollAnim || this.zoomAnim);
  }
  get busy() {
    return !!(this.zoomGoal || this.zoomAnim || this.glide || this.scrollAnim || this.inertia);
  }

  /** Alle Ziele verwerfen; die Ansicht bleibt, wo sie gezeichnet ist. */
  cancel() {
    this.zoomGoal = this.zoomAnim = this.glide = this.scrollAnim = this.inertia = null;
  }

  /** Der Nutzer greift ein (Rad, Ziehen): Fahrten und Auslaufen enden, Rad-Ziele bleiben nur, wenn `keepGoals`. */
  takeOver(keepGoals = false) {
    this.zoomAnim = this.scrollAnim = this.inertia = null;
    if (!keepGoals) this.zoomGoal = this.glide = null;
  }

  /** Ein Bild weiter. Liefert true, solange sich noch etwas bewegt (dann ist das nächste Bild nötig). */
  step(c: SheetController, now: number): boolean {
    if (!this.busy) {
      this.clock.reset();
      return false;
    }
    const dt = this.clock.tick(now);
    let zoomChanged = false;
    let moved = false;

    // ---- Zoom ----
    if (this.zoomAnim) {
      const z = this.zoomAnim;
      const t = Math.max(0, Math.min(1, (now - z.t0) / z.dur));
      const lz = Math.log(z.z0) + (Math.log(z.z1) - Math.log(z.z0)) * z.ease(t);
      c.zoomLive(t >= 1 ? z.z1 : Math.exp(lz), z.a, true);
      zoomChanged = moved = true;
      if (t >= 1) this.zoomAnim = null;
    } else if (this.zoomGoal) {
      const g = this.zoomGoal;
      const lt = Math.log(g.z);
      const ln = approach(Math.log(c.zoom), lt, dt, TAU.zoom);
      const done = Math.abs(ln - lt) < 0.0012;
      c.zoomLive(done ? g.z : Math.exp(ln), g.a, true);
      zoomChanged = moved = true;
      if (done) this.zoomGoal = null;
    }

    // ---- Verschieben ----
    if (this.scrollAnim) {
      const s = this.scrollAnim;
      const t = Math.max(0, Math.min(1, (now - s.t0) / s.dur));
      const e = EASE.outQuint(t);
      c.scrollX = s.x0 + (s.x1 - s.x0) * e;
      c.scrollY = s.y0 + (s.y1 - s.y0) * e;
      moved = true;
      if (t >= 1) {
        this.scrollAnim = null;
        c.clampScroll();
      }
    } else if (this.glide && !this.zoomBusy) {
      const g = this.glide;
      // das Ziel kann nach einem Zoom oder einer Grössenänderung hinter dem neuen Ende liegen: sonst endet das Gleiten nie
      const m = c.maxScroll();
      g.x = Math.max(0, Math.min(g.x, m.x));
      g.y = Math.max(0, Math.min(g.y, m.y));
      let x = approach(c.scrollX, g.x, dt, TAU.scroll);
      let y = approach(c.scrollY, g.y, dt, TAU.scroll);
      if (Math.hypot(x - g.x, y - g.y) < SNAP_PX) {
        x = g.x;
        y = g.y;
        this.glide = null;
      }
      c.scrollX = x;
      c.scrollY = y;
      c.clampScroll();
      moved = true;
    } else if (this.inertia && !this.zoomBusy) {
      const i = this.inertia;
      const px = c.scrollX;
      const py = c.scrollY;
      c.scrollX += i.vx * dt;
      c.scrollY += i.vy * dt;
      c.clampScroll();
      // am Rand der Ansicht stirbt die Geschwindigkeit in dieser Richtung
      if (c.scrollX === px) i.vx = 0;
      if (c.scrollY === py) i.vy = 0;
      const k = Math.exp(-dt / TAU.inertia);
      i.vx *= k;
      i.vy *= k;
      moved = true;
      if (Math.hypot(i.vx, i.vy) < STOP_V) this.inertia = null;
    }

    if (moved) {
      c.dirty = true;
      c.overDirty = true;
    }
    if (zoomChanged) c.onChange();
    const still = this.busy;
    if (!still) {
      this.clock.reset();
      c.camSettled();
    }
    return still;
  }
}
