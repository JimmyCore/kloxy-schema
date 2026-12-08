// Ebenen des Overlays, die an das Blatt gebunden sind: Raster, Pfadeinteilung, Sperren, Anschlusspunkte, Schema-Färbung,
// Revisionsmarken und Prüfbereich. Zeichnen auf `c.octx`; die Reihenfolge legt `overlay.ts` fest.

import { REV_COLORS } from "./checkState";
import { cloudPath } from "./cloud";
import type { SheetController } from "./controller";
import type { Item } from "./decode";
import { drawItems, type Cam } from "./render";
import type { Slot } from "./types";

export type Paint = (num: number, f: (items: Item[], cam: Cam) => void) => void;

/** Zeichnet `f` mit der Kamera des Blatts `num` (nichts, wenn das Blatt fehlt oder nicht geladen ist). */
export function makePaint(c: SheetController, slots: Slot[]): Paint {
  return (num, f) => {
    const s = slots.find((q) => q.num === num);
    const p = c.pages.find((q) => q.info.num === num);
    if (!s || !p?.data) return;
    f(p.data.items, { zoom: c.zoom, ox: s.left, oy: s.top - c.scrollY, paperH: p.info.paper[3], dpr: c.dpr });
  };
}

/** Schein im Overlay einschalten (nur wenn die Vorlage ihn will); `glowOff` setzt ihn zurück. Nie auf dem Basisbild. */
export function glowOn(c: SheetController, color: string) {
  if (c.theme.glow > 0) {
    c.octx.shadowColor = color;
    c.octx.shadowBlur = c.theme.glow * c.dpr;
  }
}

export function glowOff(c: SheetController) {
  if (c.theme.glow > 0) {
    c.octx.shadowBlur = 0;
    c.octx.shadowColor = "rgba(0,0,0,0)";
  }
}

/** Kleinster Abstand zweier Rasterlinien am Bildschirm (CSS-Pixel). */
export const GRID_MIN_PX = 8;

/**
 * Abstand des gezeichneten Rasters in Blatteinheiten: der eingestellte Abstand, bei kleinem Zoom das Vielfache (2, 5, 10, 20, 50 …),
 * das mindestens `GRID_MIN_PX` auf den Bildschirm bringt (wie in CAD-Programmen). Der Fang rechnet weiter mit dem eingestellten Abstand.
 */
export function gridDisplayStep(step: number, zoom: number): number {
  if (!(step > 0) || !(zoom > 0)) return step > 0 ? step : 10;
  let m = 1;
  const ladder = [2, 5, 10];
  let i = 0;
  while (step * m * zoom < GRID_MIN_PX && m < 1e6) {
    m = ladder[i % 3] * 10 ** Math.floor(i / 3);
    i++;
  }
  return step * m;
}

/**
 * Raster (F7): Punkte, Kreuze oder Linien im Rasterabstand (Einstellung oder Weite des Blatts, vom Nullpunkt des Blatts aus).
 * Jede n-te Linie (Einstellung oder Vorlage) ist Hauptraster und stärker. Liegen die Linien zu eng, wird das Raster gröber
 * (`gridDisplayStep`), es verschwindet nicht. Am Nullpunkt steht eine Marke, bei Linien laufen die Achsen durch.
 */
export function drawGrid(c: SheetController, slots: Slot[]) {
  const ctx = c.octx;
  if (!c.showGrid) return;
  const g = c.theme.grid;
  const every = g.majorOn ? g.every : 0;
  const isMajor = (k: number) => every > 1 && (((k % every) + every) % every) === 0;
  for (const s of slots) {
    const p = c.pages.find((q) => q.info.num === s.num);
    const top = s.top - c.scrollY;
    if (!p || top > c.vh || top + s.h < 0) continue;
    const step = gridDisplayStep(c.gridStep > 0 ? c.gridStep : p.data?.grid || 10, c.zoom);
    // der angezeigte Abstand ist nie enger als GRID_MIN_PX: das Raster verschwindet beim Auszoomen nicht, es wird gröber
    const fine = true;
    const major = every > 1;
    const [pw, ph] = [p.info.paper[2], p.info.paper[3]];
    const [zx, zy] = p.data?.zero ?? [0, 0];
    const sx = (x: number) => s.left + x * c.zoom;
    const sy = (y: number) => top + (ph - y) * c.zoom;
    // sichtbarer Bereich des Blatts in Blatteinheiten
    const yLo = Math.max(0, ph - (c.vh - top) / c.zoom);
    const yHi = Math.min(ph, ph + top / c.zoom);
    const kx0 = Math.ceil((0 - zx) / step), kx1 = Math.floor((pw - zx) / step);
    const ky0 = Math.ceil((yLo - zy) / step), ky1 = Math.floor((yHi - zy) / step);
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    if (c.gridStyle === "linien") {
      // erst das feine Raster ohne die Hauptlinien, dann diese in ihrer Farbe (keine doppelte Deckkraft)
      for (const lvl of [false, true]) {
        if (!lvl && !fine) continue;
        if (lvl && !major) continue;
        const st = lvl ? g.major : g.fine;
        ctx.strokeStyle = st.line;
        ctx.lineWidth = st.width;
        ctx.beginPath();
        for (let kx = kx0; kx <= kx1; kx++) {
          if (isMajor(kx) !== lvl) continue;
          const x = Math.round(sx(zx + kx * step)) + 0.5;
          ctx.moveTo(x, sy(yHi));
          ctx.lineTo(x, sy(yLo));
        }
        for (let ky = ky0; ky <= ky1; ky++) {
          if (isMajor(ky) !== lvl) continue;
          const y = Math.round(sy(zy + ky * step)) + 0.5;
          ctx.moveTo(sx(0), y);
          ctx.lineTo(sx(pw), y);
        }
        ctx.stroke();
      }
    } else {
      const cross = c.gridStyle === "kreuze";
      for (const lvl of [false, true]) {
        if (!lvl && !fine) continue;
        if (lvl && !major) continue;
        ctx.fillStyle = lvl ? g.major.dot : g.fine.dot;
        // Hauptpunkt: Kreuzung zweier Hauptlinien, etwas grösser
        const arm = lvl ? 4.5 : 3;
        const dot = lvl ? 2.5 : 1.5;
        for (let ky = ky0; ky <= ky1; ky++) {
          const y = sy(zy + ky * step);
          const my = isMajor(ky);
          for (let kx = kx0; kx <= kx1; kx++) {
            if ((my && isMajor(kx)) !== lvl) continue;
            const x = sx(zx + kx * step);
            if (cross) {
              ctx.fillRect(x - arm, y - 0.5, 2 * arm, 1);
              ctx.fillRect(x - 0.5, y - arm, 1, 2 * arm);
            } else ctx.fillRect(x - dot / 2, y - dot / 2, dot, dot);
          }
        }
      }
    }
    // Nullpunkt: Achsen (Linien) und Marke
    const ax = zx > 0.5 && zx < pw - 0.5;
    const ay = zy > 0.5 && zy < ph - 0.5;
    if (c.gridStyle === "linien") {
      ctx.strokeStyle = c.theme.axes.color;
      ctx.lineWidth = c.theme.axes.width;
      ctx.beginPath();
      if (ax) {
        const x = Math.round(sx(zx)) + 0.5;
        ctx.moveTo(x, sy(yHi));
        ctx.lineTo(x, sy(yLo));
      }
      if (ay && zy >= yLo && zy <= yHi) {
        const y = Math.round(sy(zy)) + 0.5;
        ctx.moveTo(sx(0), y);
        ctx.lineTo(sx(pw), y);
      }
      ctx.stroke();
    }
    if (ax && ay && zy >= yLo && zy <= yHi) {
      const x = Math.round(sx(zx)) + 0.5, y = Math.round(sy(zy)) + 0.5;
      ctx.strokeStyle = c.theme.accent;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(x - 6, y);
      ctx.lineTo(x + 6, y);
      ctx.moveTo(x, y - 6);
      ctx.lineTo(x, y + 6);
      ctx.stroke();
    }
  }
}

/**
 * Raster am Zeiger: ist das Raster (F7) aus, zeigen Zeichenwerkzeuge einen Fleck aus 5 × 5 Rasterpunkten um den Fangpunkt, nach aussen
 * ausblendend. Man sieht, wohin es rastet, ohne das ganze Raster. Der Fleck ist eine reine Funktion des Fangpunkts (kein Gleiten).
 */
export function drawLocalGrid(c: SheetController, paint: Paint) {
  if (!c.localGrid || c.showGrid || c.tool === "select" || !c.snapPt || c.overlayPage < 0 || c.altDown) return;
  const sp = c.snapPt;
  const p = c.pages.find((q) => q.info.num === c.overlayPage);
  if (!p?.data) return;
  const step = gridDisplayStep(c.gridStep > 0 ? c.gridStep : p.data.grid || 10, c.zoom);
  const [zx, zy] = p.data.zero;
  const ctx = c.octx;
  paint(c.overlayPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    const kx = Math.round((sp[0] - zx) / step), ky = Math.round((sp[1] - zy) / step);
    const sx = cam.ox + sp[0] * cam.zoom, sy = cam.oy + (cam.paperH - sp[1]) * cam.zoom;
    const reach = 2.7 * step * cam.zoom;
    ctx.fillStyle = c.theme.grid.major.dot;
    for (let i = -2; i <= 2; i++) {
      for (let j = -2; j <= 2; j++) {
        const x = cam.ox + (zx + (kx + i) * step) * cam.zoom;
        const y = cam.oy + (cam.paperH - (zy + (ky + j) * step)) * cam.zoom;
        const a = 1 - Math.hypot(x - sx, y - sy) / reach;
        if (a <= 0.02) continue;
        ctx.globalAlpha = a * a;
        ctx.fillRect(Math.round(x) - 1, Math.round(y) - 1, 2, 2);
      }
    }
    ctx.globalAlpha = 1;
  });
}

/** Erworbene Spurpunkte: ein kleines Kreuz, solange das Werkzeug läuft (von dort laufen Spuren zum Zeiger). */
export function drawAcquired(c: SheetController, paint: Paint) {
  if (!c.acquired.length || c.overlayPage < 0 || c.tool === "select") return;
  const ctx = c.octx;
  paint(c.overlayPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.strokeStyle = c.theme.track.color;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (const [x0, y0] of c.acquired) {
      const x = Math.round(cam.ox + x0 * cam.zoom) + 0.5, y = Math.round(cam.oy + (cam.paperH - y0) * cam.zoom) + 0.5;
      ctx.moveTo(x - 4, y - 4);
      ctx.lineTo(x + 4, y + 4);
      ctx.moveTo(x + 4, y - 4);
      ctx.lineTo(x - 4, y + 4);
    }
    ctx.stroke();
  });
}

/**
 * Marken der Leitungsvorschau (vom Kern, dieselbe Regel wie das Zeichnen): Punkt = Verbindungspunkt wird gesetzt, Ring doppelt =
 * die Leitung endet hier am Anschluss, Ring = Anfang der laufenden Leitung, Bogen = kreuzt eine andere ohne Verbindung. Ohne Glättung.
 */
export function drawLineMarks(c: SheetController, paint: Paint) {
  if (!c.lineMarks.length || c.overlayPage < 0 || c.tool !== "line") return;
  const ctx = c.octx;
  paint(c.overlayPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.setLineDash([]);
    for (const m of c.lineMarks) {
      const x = cam.ox + m.p[0] * cam.zoom;
      const y = cam.oy + (cam.paperH - m.p[1]) * cam.zoom;
      ctx.beginPath();
      switch (m.kind) {
        case "dot":
          ctx.fillStyle = c.theme.preview;
          ctx.arc(x, y, Math.max(2.6, Math.min(4.5, 1.8 * cam.zoom + 1.4)), 0, Math.PI * 2);
          ctx.fill();
          break;
        case "start":
          ctx.strokeStyle = c.theme.preview;
          ctx.lineWidth = 1.2;
          ctx.arc(x, y, 6, 0, Math.PI * 2);
          ctx.stroke();
          break;
        case "end":
          ctx.strokeStyle = c.theme.snap;
          ctx.lineWidth = 1.5;
          ctx.arc(x, y, 5, 0, Math.PI * 2);
          ctx.moveTo(x + 8.5, y);
          ctx.arc(x, y, 8.5, 0, Math.PI * 2);
          ctx.stroke();
          break;
        case "cross":
          // die Stelle unter dem Bogen wird zugedeckt: die andere Leitung läuft darunter durch
          ctx.fillStyle = c.look.paper;
          ctx.arc(x, y, 4.2, 0, Math.PI * 2);
          ctx.fill();
          ctx.beginPath();
          ctx.strokeStyle = c.theme.preview;
          ctx.lineWidth = 1.4;
          ctx.arc(x, y, 4.2, Math.PI, 0);
          ctx.stroke();
          break;
        default:
          break;
      }
    }
  });
}

/**
 * Hover im Auswahl-Werkzeug: Enden der Leitung und Anschlüsse des Geräts. Offene (frei) in der Akzentfarbe, belegte (verbunden)
 * grün, wie die Anschlusspunkte des Blatts. `alpha` ist die Deckkraft des Hovers (er blendet ein und aus).
 */
export function drawHoverMarks(c: SheetController, paint: Paint, alpha: number) {
  // Leitungswerkzeug: Anschlüsse des Geräts nahe dem Zeiger (ohne Umriss, also ohne Einblenden: sofort und voll)
  if (c.tool === "line" && c.hoverMarks.length && c.hoverPage >= 0 && !c.sim.active) alpha = 1;
  else if (!c.hoverMarks.length || c.hoverPage < 0 || c.tool !== "select" || c.sim.active || alpha < 0.02) return;
  const ctx = c.octx;
  paint(c.hoverPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.setLineDash([]);
    ctx.globalAlpha = alpha;
    for (const m of c.hoverMarks) {
      const x = cam.ox + m.p[0] * cam.zoom;
      const y = cam.oy + (cam.paperH - m.p[1]) * cam.zoom;
      const open = m.kind === "end_open" || m.kind === "pin_open";
      ctx.beginPath();
      if (m.kind === "end_open" || m.kind === "end_joined") {
        // Leitungsende: Ring (offen: Akzent, verbunden: grün)
        ctx.lineWidth = 1.6;
        ctx.strokeStyle = open ? c.theme.accent : c.theme.ai;
        ctx.arc(x, y, 5, 0, Math.PI * 2);
        ctx.stroke();
      } else {
        // Geräteanschluss: gefüllter Punkt mit Rand in Papierfarbe
        ctx.lineWidth = 1.2;
        ctx.strokeStyle = c.look.paper;
        ctx.fillStyle = open ? c.theme.accent : c.theme.ai;
        ctx.arc(x, y, 3.8, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      }
    }
    ctx.globalAlpha = 1;
  });
}

/** Pfadeinteilung (Einstellung): die Spalten des Formulars als gestrichelte Hilfslinien im Rahmen. */
export function drawColumns(c: SheetController, slots: Slot[]) {
  const ctx = c.octx;
  if (c.showPaths) {
    for (const s of slots) {
      const p = c.pages.find((q) => q.info.num === s.num);
      const top = s.top - c.scrollY;
      if (!p?.data || !p.info.columns || top > c.vh || top + s.h < 0) continue;
      const [x0, dx, n] = p.info.columns;
      const [fx, fy, fw, fh] = p.data.frame;
      const ph = p.info.paper[3];
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.columns.color;
      ctx.lineWidth = c.theme.columns.width;
      ctx.setLineDash(c.theme.columns.dash);
      ctx.beginPath();
      for (let k = 0; k <= n; k++) {
        const x = x0 + k * dx;
        if (x < fx - 0.5 || x > fx + fw + 0.5) continue;
        const sxp = Math.round(s.left + x * c.zoom) + 0.5;
        ctx.moveTo(sxp, top + (ph - (fy + fh)) * c.zoom);
        ctx.lineTo(sxp, top + (ph - fy) * c.zoom);
      }
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }
}

/** Gesperrte Objekte: gestrichelter Rahmen und kleines Schloss an der oberen rechten Ecke. */
export function drawLocks(c: SheetController, slots: Slot[], paint: Paint) {
  const ctx = c.octx;
  for (const s of slots) {
    const p = c.pages.find((q) => q.info.num === s.num);
    if (!p?.locks.length || s.top - c.scrollY > c.vh || s.top + s.h - c.scrollY < 0) continue;
    paint(s.num, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.label;
      ctx.fillStyle = c.theme.label;
      ctx.lineWidth = 1;
      for (const b of p.locks) {
        const x0 = cam.ox + b[0] * cam.zoom - 2, x1 = cam.ox + b[2] * cam.zoom + 2;
        const y0 = cam.oy + (cam.paperH - b[3]) * cam.zoom - 2, y1 = cam.oy + (cam.paperH - b[1]) * cam.zoom + 2;
        ctx.setLineDash([3, 3]);
        ctx.strokeRect(x0, y0, x1 - x0, y1 - y0);
        ctx.setLineDash([]);
        // Schloss: Bügel und Körper
        const gx = x1 - 4, gy = y0 - 3;
        ctx.beginPath();
        ctx.arc(gx, gy - 3, 2.6, Math.PI, 0);
        ctx.stroke();
        ctx.fillRect(gx - 4.5, gy - 3, 9, 6.5);
      }
    });
  }
}

/** Anschlusspunkte immer anzeigen: frei orange, belegt grün. */
export function drawPins(c: SheetController, slots: Slot[], paint: Paint) {
  const ctx = c.octx;
  if (c.pinsAlways) {
    for (const s of slots) {
      const p = c.pages.find((q) => q.info.num === s.num);
      if (!p?.pins.length || s.top - c.scrollY > c.vh || s.top + s.h - c.scrollY < 0) continue;
      paint(s.num, (_items, cam) => {
        ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
        const r = Math.max(2, Math.min(4, 1.6 * cam.zoom + 1));
        for (const d of p.pins) {
          const x = cam.ox + d.pt[0] * cam.zoom, y = cam.oy + (cam.paperH - d.pt[1]) * cam.zoom;
          ctx.fillStyle = d.connected ? c.theme.ai : c.theme.accent;
          ctx.beginPath();
          ctx.arc(x, y, r, 0, Math.PI * 2);
          ctx.fill();
        }
      });
    }
  }
}

/** Schema eingeschaltet: Leitungen in der Farbe ihrer Spannung (tot = grau), Geräte unter Spannung, betätigt, ausgelöst. */
export function drawSim(c: SheetController, slots: Slot[], paint: Paint) {
  const ctx = c.octx;
  if (c.sim.active) {
    for (const s of slots) {
      const top = s.top - c.scrollY;
      if (top > c.vh || top + s.h < 0) continue;
      const pg = c.pages.find((q) => q.info.num === s.num);
      const e = pg?.data ? c.sim.entry(s.num, pg.data) : null;
      if (!e) continue;
      paint(s.num, (_items, cam) => {
        // gewähltes Potential: breiter Streifen unter den Leitungen, die übrigen treten zurück
        ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
        for (const g of e.groups) {
          if (!g.focus) continue;
          ctx.strokeStyle = c.sim.css(g.color, c.look);
          ctx.globalAlpha = 0.35;
          ctx.lineWidth = 7;
          ctx.lineCap = "round";
          ctx.lineJoin = "round";
          ctx.beginPath();
          for (const it of g.items) {
            if (it.k !== 0 || it.pts.length < 4) continue;
            const q = it.pts;
            ctx.moveTo(cam.ox + q[0] * cam.zoom, cam.oy + (cam.paperH - q[1]) * cam.zoom);
            for (let i = 2; i < q.length; i += 2) ctx.lineTo(cam.ox + q[i] * cam.zoom, cam.oy + (cam.paperH - q[i + 1]) * cam.zoom);
          }
          ctx.stroke();
          ctx.lineCap = "butt";
        }
        ctx.globalAlpha = 1;
        for (const g of e.groups) {
          if (!g.items.length) continue;
          ctx.globalAlpha = c.sim.focusOn && !g.focus ? 0.3 : 1;
          drawItems(ctx, g.items, cam, { tint: c.sim.css(g.color, c.look) });
        }
        ctx.globalAlpha = 1;
        for (const d of e.devices) if (d.items.length) drawItems(ctx, d.items, cam, { tint: c.sim.css(d.color, c.look) });
        // Kurzschluss: betroffene Leitungen rot gestrichelt darüber
        const shorts = c.sim.shorts.get(s.num);
        if (shorts?.size) {
          ctx.strokeStyle = "#e5252a";
          ctx.lineWidth = 2.5;
          ctx.setLineDash([6, 4]);
          ctx.lineCap = "butt";
          ctx.beginPath();
          for (const it of pg!.data!.items) {
            if (it.k !== 0 || it.pts.length < 4 || !shorts.has(it.obj)) continue;
            const q = it.pts;
            ctx.moveTo(cam.ox + q[0] * cam.zoom, cam.oy + (cam.paperH - q[1]) * cam.zoom);
            for (let i = 2; i < q.length; i += 2) ctx.lineTo(cam.ox + q[i] * cam.zoom, cam.oy + (cam.paperH - q[i + 1]) * cam.zoom);
          }
          ctx.stroke();
          ctx.setLineDash([]);
        }
      });
    }
  }
}

/** Änderungen der Revision: Wolken in der Farbe der Art (neu grün, geändert orange, verschoben blau, entfallen rot). */
export function drawRevMarks(c: SheetController, slots: Slot[], paint: Paint) {
  const ctx = c.octx;
  if (c.revMarks.size) {
    for (const s of slots) {
      const list = c.revMarks.get(s.num);
      const top = s.top - c.scrollY;
      if (!list || top > c.vh || top + s.h < 0) continue;
      paint(s.num, (_items, cam) => {
        ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
        ctx.lineWidth = 1.6;
        for (const k of list) {
          const b = (k.new_box ?? k.old_box)!;
          const m = 5;
          const x0 = cam.ox + (b[0] - m) * cam.zoom, x1 = cam.ox + (b[2] + m) * cam.zoom;
          const y0 = cam.oy + (cam.paperH - (b[3] + m)) * cam.zoom, y1 = cam.oy + (cam.paperH - (b[1] - m)) * cam.zoom;
          ctx.strokeStyle = c.theme.rev[k.kind] ?? c.theme.rev["geändert"] ?? REV_COLORS["geändert"];
          ctx.setLineDash(k.new_box ? [] : [5, 3]);
          cloudPath(ctx, x0, y0, x1, y1, Math.max(6, Math.min(14, (x1 - x0 + (y1 - y0)) / 12)));
          ctx.stroke();
        }
        ctx.setLineDash([]);
      });
    }
  }
}

/** Bereich prüfen: der Rahmen des betrachteten Bereichs. */
export function drawAreaBox(c: SheetController, paint: Paint) {
  const ctx = c.octx;
  if (c.areaBox) {
    const a = c.areaBox;
    paint(a.page, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      const x0 = cam.ox + a.rect[0] * cam.zoom, x1 = cam.ox + a.rect[2] * cam.zoom;
      const y0 = cam.oy + (cam.paperH - a.rect[3]) * cam.zoom, y1 = cam.oy + (cam.paperH - a.rect[1]) * cam.zoom;
      ctx.strokeStyle = c.theme.sel;
      ctx.lineWidth = 1.5;
      ctx.setLineDash([8, 5]);
      ctx.strokeRect(x0, y0, x1 - x0, y1 - y0);
      ctx.setLineDash([]);
    });
  }
}
