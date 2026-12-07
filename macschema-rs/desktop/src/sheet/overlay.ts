// Overlay-Ebene: Hover, Auswahl, Ziehen, Vorschau, Zeiger der Agenten. Die Reihenfolge der Ebenen ist Teil des Aussehens.
// Die an das Blatt gebundenen Ebenen (Raster, Sperren, Schema, Revision …) stehen in `overlayLayers.ts`.

import type { Place } from "./agentPointer";
import type { SheetController } from "./controller";
import type { PlacePlan } from "../ipc";
import type { Item, PathItem } from "./decode";
import { drawAcquired, drawAreaBox, drawColumns, drawGrid, drawHoverMarks, drawLineMarks, drawLocalGrid, drawLocks, drawPins, drawRevMarks, drawSim, glowOff, glowOn, makePaint, type Paint } from "./overlayLayers";
import { approach, reducedMotion } from "./motion";
import { drawItems, type Cam } from "./render";
import type { SnapKind } from "./snapKind";
import { pushCapped } from "./types";

/** Zeigergeschwindigkeit (px/ms), unter der der Zeiger als ruhig gilt und die Beschriftungen einblenden */
const CALM_V = 0.45;
const MONO = '11px "Cascadia Mono", Consolas, monospace';
/** Beschriftung am Zeiger, wenn die Vorschau über die Seite reicht (das Blatt ist die Seite, daneben gibt es keinen Platz) */
const OFF_SHEET = "ausserhalb des Blatts";

/** Verbindungsvorschläge (gestrichelt, grün) mit Punkt am Ziel; `links` in Blatteinheiten. */
/**
 * Verbindungsvorschläge. `faint`: nur eine Vorschau (das schwebende Symbol, noch nicht übernehmbar) – dünn, fein gestrichelt, ohne
 * Punkte, damit sie sich klar von den Vorschlägen unterscheidet, die Enter zieht.
 */
function drawAutoLinks(c: SheetController, cam: Cam, links: [number, number, number, number][], faint = false) {
  const ctx = c.octx;
  ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
  ctx.strokeStyle = c.theme.ai;
  ctx.fillStyle = c.theme.ai;
  ctx.lineWidth = faint ? 1 : 1.5;
  ctx.setLineDash(faint ? [2, 3] : [6, 4]);
  ctx.beginPath();
  for (const [x0, y0, x1, y1] of links) {
    ctx.moveTo(cam.ox + x0 * cam.zoom, cam.oy + (cam.paperH - y0) * cam.zoom);
    ctx.lineTo(cam.ox + x1 * cam.zoom, cam.oy + (cam.paperH - y1) * cam.zoom);
  }
  ctx.stroke();
  ctx.setLineDash([]);
  if (faint) return;
  for (const l of links) {
    ctx.beginPath();
    ctx.arc(cam.ox + l[2] * cam.zoom, cam.oy + (cam.paperH - l[3]) * cam.zoom, 3, 0, Math.PI * 2);
    ctx.fill();
  }
}

/**
 * Plan des Symbol-Werkzeugs zeichnen: die Leitungen, in die eingebunden wird, leuchten in der Auswahlfarbe, die Lücke dazwischen ist
 * zugedeckt, das Schattenbild steht in den echten Farben des Symbols (60 % Deckkraft), die Anschlüsse als Kreise (grün: wird
 * verbunden, orange: bleibt offen) und gestrichelt die Verbindungsvorschläge, sobald der Zeiger ruht. Alles ohne Glättung.
 */
function drawPlacePlan(c: SheetController, plan: PlacePlan, paint: Paint) {
  const ctx = c.octx;
  paint(c.overlayPage, (_items, cam) => {
    const X = (x: number) => cam.ox + x * cam.zoom;
    const Y = (y: number) => cam.oy + (cam.paperH - y) * cam.zoom;
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.lineCap = "butt";
    // Leitungen, in die eingebunden wird: die Reststücke leuchten, die Lücke wird zugedeckt (dort steht gleich das Gerät)
    if (plan.wires.length) {
      glowOn(c, c.theme.sel);
      ctx.strokeStyle = c.theme.sel;
      ctx.lineWidth = 2.2;
      ctx.beginPath();
      plan.wires.forEach((w, i) => {
        const g = plan.gaps[i];
        if (!g) return;
        ctx.moveTo(X(w[0]), Y(w[1]));
        ctx.lineTo(X(g[0]), Y(g[1]));
        ctx.moveTo(X(g[2]), Y(g[3]));
        ctx.lineTo(X(w[2]), Y(w[3]));
      });
      ctx.stroke();
      glowOff(c);
      ctx.strokeStyle = c.look.paper;
      ctx.lineWidth = 4;
      ctx.beginPath();
      for (const g of plan.gaps) {
        ctx.moveTo(X(g[0]), Y(g[1]));
        ctx.lineTo(X(g[2]), Y(g[3]));
      }
      ctx.stroke();
    }
    // Schattenbild in den echten Farben; ragt es über die Seite, in der Warnfarbe (der Klick würde abgelehnt)
    const ghost = c.placeGhostItems();
    if (ghost) {
      ctx.globalAlpha = c.offSheet ? 0.9 : 0.6;
      drawItems(ctx, ghost, cam, c.offSheet ? { offset: plan.at, tint: c.theme.danger } : { offset: plan.at, map: c.look.map });
      ctx.globalAlpha = 1;
      ctx.setLineDash([]);
    }
    // Anschlüsse: grün = wird verbunden, orange = bleibt offen
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.lineWidth = 1.2;
    ctx.strokeStyle = c.look.paper;
    for (const p of plan.pins) {
      ctx.fillStyle = p.connected ? c.theme.ai : c.theme.accent;
      ctx.beginPath();
      ctx.arc(X(p.p[0]), Y(p.p[1]), 3.6, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    }
    if (plan.auto.length) drawAutoLinks(c, cam, plan.auto, true);
  });
}

/** Form der Fang-Marke je Art (Vorbild AutoCAD): Anschluss Kreis, Endpunkt Quadrat, auf Leitung Raute, Schnittpunkt X, Spur kleines Kreuz; Raster ein Punkt, frei nichts. */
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
      // Einfügepunkt eines Symbols: Kreuz in einem kleinen Kreis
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

/** Fadenkreuz am Fangpunkt: klein (je 12 px Arm) oder über die ganze Ansicht; in der Mitte bleibt eine Lücke für die Fang-Marke. */
function drawCrosshair(c: SheetController, ctx: CanvasRenderingContext2D, x: number, y: number) {
  const gap = 7;
  // auf ganze Gerätepixel: dünn und scharf
  const px = Math.round(x * c.dpr) / c.dpr + 0.5 / c.dpr;
  const py = Math.round(y * c.dpr) / c.dpr + 0.5 / c.dpr;
  const full = c.crosshair === "ganz";
  const arm = full ? Math.max(c.vw, c.vh) : 12 + gap;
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

const num1 = (v: number) => (Math.round(v * 10) / 10).toFixed(1).replace(".", ",").replace("-", "\u2212");

/** Versatz der laufenden Handlung in Blatteinheiten (Leitung: Anfang bis Zeiger; Verschieben: Zug). */
function deltaOf(c: SheetController): [number, number] | null {
  if (c.drag && c.dragPage >= 0) return c.drag.d;
  if (c.preview.length && c.tool !== "feeder" && c.tool !== "kit") {
    const a = c.preview[0];
    const b = c.preview[c.preview.length - 1];
    return [b[2] - a[0], b[3] - a[1]];
  }
  return null;
}

/** Beschriftung am Zeiger: Art des Fangpunkts, Hinweis des Kerns, Versatz. Klein, ohne Rahmen, blendet bei schneller Bewegung aus. */
function drawReadout(c: SheetController, ctx: CanvasRenderingContext2D, x: number, y: number, lines: { t: string; a: number }[]) {
  const shown = lines.filter((l) => l.a > 0.02);
  if (!shown.length) return;
  ctx.font = MONO;
  ctx.textBaseline = "alphabetic";
  let w = 0;
  for (const l of shown) w = Math.max(w, ctx.measureText(l.t).width);
  // Breite in Stufen, damit der Kasten beim Tippen und Ziehen nicht zittert
  w = Math.ceil((w + 12) / 12) * 12;
  const h = shown.length * 15 + 6;
  let bx = x + 14;
  let by = y + 14;
  if (bx + w > c.vw - 4) bx = x - 14 - w;
  if (by + h > c.vh - 4) by = y - 14 - h;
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

/** Auswahl zeichnen: erst dezenter Schein (breiter, halbtransparent), dann die Linien in der Auswahlfarbe, bei Vorlagen mit Schein leuchtend. */
/** Auswahl: klar und kantig, die Objekte in der Auswahlfarbe, ohne Schein und ohne Weichzeichnen (Anhaltspunkte: `drawGrips`). */
function drawSelected(c: SheetController, items: Item[], cam: Cam, only: Set<number>, offset?: [number, number]) {
  drawItems(c.octx, items, cam, { only, tint: c.theme.sel, offset });
}

/**
 * Anhaltspunkte der Auswahl (vom Kern): Rahmenecken der gewählten Geräte als Winkel, Anschlüsse als kleine Quadrate; dazu die
 * Griffe der gewählten Leitungen (Enden und Knicke hohl, Mitten voll). Der Griff unter dem Zeiger ist gefüllt und grösser.
 * Alles auf ganze Pixel gesetzt, ohne Blenden.
 */
function drawGrips(c: SheetController, paint: ReturnType<typeof makePaint>) {
  if (c.selPage < 0 || c.drag || c.tool !== "select" || (!c.grips.length && !c.handles.length)) return;
  const ctx = c.octx;
  paint(c.selPage, (_items, cam) => {
    ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
    ctx.setLineDash([]);
    const X = (v: number) => Math.round(cam.ox + v * cam.zoom) + 0.5;
    const Y = (v: number) => Math.round(cam.oy + (cam.paperH - v) * cam.zoom) + 0.5;
    // Rahmenecken: je vier Punkte (unten links, unten rechts, oben rechts, oben links), Winkel nach innen, 4 px Abstand
    ctx.strokeStyle = c.theme.sel;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    const corners = c.grips.filter((g) => g[1] === 1);
    for (let k = 0; k + 3 < corners.length; k += 4) {
      const [x0, x1] = [X(corners[k][0][0]) - 4, X(corners[k + 1][0][0]) + 4];
      const [y0, y1] = [Y(corners[k][0][1]) + 4, Y(corners[k + 2][0][1]) - 4];
      const a = Math.max(5, Math.min(10, (x1 - x0) / 4, (y0 - y1) / 4));
      for (const [x, y, dx, dy] of [[x0, y0, 1, -1], [x1, y0, -1, -1], [x1, y1, -1, 1], [x0, y1, 1, 1]]) {
        ctx.moveTo(x + dx * a, y);
        ctx.lineTo(x, y);
        ctx.lineTo(x, y + dy * a);
      }
    }
    ctx.stroke();
    // Anschlüsse der gewählten Geräte: kleine Quadrate in der Auswahlfarbe mit Rand in Papierfarbe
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
    // Griffe der gewählten Leitungen: Enden und Knicke hohle Quadrate, Stückmitten volle
    ctx.lineWidth = 1.5;
    for (const [p, kind] of c.handles) {
      const x = X(p[0]) - 0.5;
      const y = Y(p[1]) - 0.5;
      ctx.fillStyle = kind === 0 ? c.look.paper : c.theme.sel;
      ctx.strokeStyle = c.theme.sel;
      ctx.fillRect(x - 4, y - 4, 8, 8);
      ctx.strokeRect(x - 4, y - 4, 8, 8);
    }
    // der Griff unter dem Zeiger: gefüllt in der Fangfarbe, grösser
    if (c.gripHover) {
      const x = X(c.gripHover[0]) - 0.5;
      const y = Y(c.gripHover[1]) - 0.5;
      ctx.fillStyle = c.theme.snap;
      ctx.fillRect(x - 5.5, y - 5.5, 11, 11);
    }
  });
}

/** Overlay neu zeichnen (Aufruf aus `SheetController.drawOverlay`). */
export function drawOverlay(c: SheetController) {
  c.overDirty = false;
  const t = performance.now();
  // Überblendungen laufen nach der Zeit (dt), nicht nach der Zahl der Bilder; bei reduzierter Bewegung sofort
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
  drawPins(c, slots, paint);
  drawSim(c, slots, paint);
  drawRevMarks(c, slots, paint);
  drawAreaBox(c, paint);
  // reicht die Vorschau über die Seite hinaus, steht sie in der Warnfarbe: Loslassen oder Klick würde abgelehnt
  const selTint = c.offSheet ? c.theme.danger : c.theme.sel;
  const pvTint = c.offSheet ? c.theme.danger : c.theme.preview;
  if (c.drag && c.dragPage >= 0) {
    const dr = c.drag;
    paint(c.dragPage, (items, cam) => {
      if (!dr.wire) drawItems(c.octx, items, cam, { only: c.selection, tint: selTint, offset: dr.d });
      const styleOf = (obj: number) => items.find((i): i is PathItem => i.k === 0 && i.obj === obj && !!i.stroke);
      const segs: { seg: [number, number, number, number]; obj: number }[] = [
        ...dr.change.map(([obj, seg]) => ({ seg, obj })),
        ...dr.add.map(([seg, obj]) => ({ seg, obj })),
      ];
      const lines: Item[] = segs.map(({ seg, obj }) => {
        const st = styleOf(obj)?.stroke ?? { width: 1, color: "rgb(0,0,0)", dash: [] };
        return { k: 0, obj: -2, closed: false, pts: new Float32Array(seg), stroke: st, fill: null };
      });
      drawItems(ctx, lines, cam, { tint: selTint });
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.fillStyle = selTint;
      for (const [, p] of dr.dots) {
        ctx.beginPath();
        ctx.arc(cam.ox + p[0] * cam.zoom, cam.oy + (cam.paperH - p[1]) * cam.zoom, Math.max(2, 1.6 * cam.zoom), 0, Math.PI * 2);
        ctx.fill();
      }
    });
    // nach dem Ziehen steht die Auswahl voll da (kein erneutes Einblenden), der Hover beginnt von vorn
    c.hoverFade.clear();
    c.selFade.clear();
  } else {
    // Auswahl und Hover: sofort und klar, ohne Ein- und Ausblenden (Rückmeldung des Nutzers: weiche Übergänge irritieren).
    // Der Hover zeichnet das Objekt unter dem Zeiger nach, aber nicht über der Auswahl (die bleibt in ihrer Farbe)
    c.selFade.clear();
    c.hoverFade.clear();
    if (c.selection.size && c.selPage >= 0) paint(c.selPage, (items, cam) => drawSelected(c, items, cam, c.selection));
    if (c.hover.size && c.hoverPage >= 0) {
      const only = c.hoverPage === c.selPage && c.selection.size ? new Set([...c.hover].filter((k) => !c.selection.has(k))) : c.hover;
      if (only.size) paint(c.hoverPage, (items, cam) => drawItems(ctx, items, cam, { only, tint: c.theme.hover }));
    }
    // Enden der Leitung und Anschlüsse des Geräts unter dem Zeiger
    // auch ohne Objekt (Feld des Schriftfelds, gesperrtes Objekt, Griff): die Zeile Auskunft steht voll da
    hoverA = c.hover.size || c.hoverText ? 1 : 0;
    drawHoverMarks(c, paint, hoverA);
  }
  // Vorschlag der KI: neue Objekte in der KI-Farbe über dem Blatt
  if (c.proposal) {
    const pr = c.proposal;
    paint(pr.page, (items, cam) => drawItems(ctx, items, cam, { only: pr.ids, tint: c.theme.ai }));
  }
  // Aufziehrahmen (AutoCAD): von links nach rechts durchgezogen = nur Umschlossenes, von rechts nach links gestrichelt = alles Berührte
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
  // Leitungsvorschau und Fangpunkt
  if (c.preview.length && c.overlayPage >= 0) {
    paint(c.overlayPage, (_items, cam) => {
      const segs = c.preview.map((seg) => ({ k: 0 as const, obj: -2, closed: false, pts: new Float32Array(seg), stroke: { width: 1, color: "rgb(0,0,0)", dash: [] as number[] }, fill: null }));
      glowOn(c, pvTint);
      drawItems(ctx, segs, cam, { tint: pvTint });
      glowOff(c);
    });
  }
  // Marken der Leitungsvorschau: Anfang, Verbindungspunkte, Ende am Anschluss, Kreuzungen
  drawLineMarks(c, paint);
  // Reihe: die Kopien der Auswahl im Schritt
  if (c.arrayPlan && c.selection.size && c.selPage >= 0 && c.tool === "array") {
    const [step, n] = c.arrayPlan;
    paint(c.selPage, (items, cam) => {
      for (let k = 1; k <= n; k++) drawItems(ctx, items, cam, { only: c.selection, tint: c.theme.ai, offset: [step[0] * k, step[1] * k] });
    });
  }
  // Anhaltspunkte der Auswahl und Griffe der gewählten Leitungen
  drawGrips(c, paint);
  // Feld des Schriftfelds unter dem Zeiger: kantiger Rahmen in der Hover-Farbe (ein Klick öffnet die Angabe)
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
  if (c.marks.length && c.overlayPage >= 0 && c.tool === "multi") {
    paint(c.overlayPage, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.sel;
      ctx.lineWidth = 1.5;
      for (const m of c.marks) ctx.strokeRect(cam.ox + m[0] * cam.zoom - 5, cam.oy + (cam.paperH - m[1]) * cam.zoom - 5, 10, 10);
    });
  }
  // Symbol setzen: Plan des Klicks (Leitung leuchtet, Lücke, Schattenbild in echten Farben, Anschlüsse, Verbindungsvorschläge)
  const placing = c.tool === "place" && !!c.placePlan && c.overlayPage >= 0;
  if (placing && c.placePlan) drawPlacePlan(c, c.placePlan, paint);
  // „typical“: Geisterbild eines Typicals (Kern liefert die Zeichenliste um die Mitte, `pr.typical mitte=x,y`)
  if (!placing && (c.tool === "place" || c.tool === "feeder" || c.tool === "terminal" || c.tool === "typical") && c.ghost && c.snapPt && c.overlayPage >= 0) {
    // Feldabgang: das Gerät steht dort, wo der Kern es setzen würde (Band unter der Klemmenlinie), die Klemmen als Quadrate;
    // ohne Plan (passt nicht aufs Blatt) kein Schattenbild
    const fp = c.tool === "feeder" ? c.feederPlan : null;
    const sp: [number, number] | null = c.tool === "feeder" ? (fp ? fp.device : null) : c.snapPt;
    if (sp) {
      paint(c.overlayPage, (_items, cam) => {
        glowOn(c, c.theme.preview);
        drawItems(ctx, c.ghost!, cam, { tint: c.theme.preview, offset: sp });
        glowOff(c);
        if (fp) {
          ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
          ctx.strokeStyle = c.theme.preview;
          ctx.lineWidth = 1.2;
          const s = Math.max(6, Math.min(16, 10 * cam.zoom));
          for (const t of fp.terms) ctx.strokeRect(Math.round(cam.ox + t[0] * cam.zoom - s / 2) + 0.5, Math.round(cam.oy + (cam.paperH - t[1]) * cam.zoom - s / 2) + 0.5, s, s);
        }
      });
    }
  }
  if (c.autoLinks.length && c.autoPage >= 0) paint(c.autoPage, (_items, cam) => drawAutoLinks(c, cam, c.autoLinks));
  if (c.tracks.length && c.overlayPage >= 0 && c.tool !== "select") {
    paint(c.overlayPage, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.track.color;
      ctx.lineWidth = c.theme.track.width;
      ctx.setLineDash(c.theme.track.dash);
      glowOn(c, c.theme.track.color);
      ctx.beginPath();
      for (const t of c.tracks) {
        // Spur von der Quelle über den Zeiger hinaus verlängern
        const [x0, y0, x1, y1] = t;
        const L = Math.hypot(x1 - x0, y1 - y0) || 1;
        const ex = x1 + ((x1 - x0) / L) * 40;
        const ey = y1 + ((y1 - y0) / L) * 40;
        ctx.moveTo(cam.ox + x0 * cam.zoom, cam.oy + (cam.paperH - y0) * cam.zoom);
        ctx.lineTo(cam.ox + ex * cam.zoom, cam.oy + (cam.paperH - ey) * cam.zoom);
      }
      ctx.stroke();
      ctx.setLineDash([]);
      glowOff(c);
    });
  }
  // Hilfslinien beim Setzen und Verschieben: gleiche Höhe oder Flucht wie ein Anschluss eines anderen Geräts, Pfadmitte. Sofort
  // und ohne Blenden (gehören zur Lage, nicht zur Beschriftung); an beiden Enden ein kleines Kreuz
  if (c.guides.length && c.overlayPage >= 0) {
    paint(c.overlayPage, (_items, cam) => {
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      ctx.strokeStyle = c.theme.snap;
      ctx.lineWidth = 1;
      ctx.setLineDash([5, 3]);
      ctx.beginPath();
      for (const g of c.guides) {
        ctx.moveTo(Math.round(cam.ox + g[0] * cam.zoom) + 0.5, Math.round(cam.oy + (cam.paperH - g[1]) * cam.zoom) + 0.5);
        ctx.lineTo(Math.round(cam.ox + g[2] * cam.zoom) + 0.5, Math.round(cam.oy + (cam.paperH - g[3]) * cam.zoom) + 0.5);
      }
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.beginPath();
      for (const g of c.guides) {
        for (const [x, y] of [[g[0], g[1]], [g[2], g[3]]]) {
          const sx = cam.ox + x * cam.zoom;
          const sy = cam.oy + (cam.paperH - y) * cam.zoom;
          ctx.moveTo(sx - 3.5, sy - 3.5);
          ctx.lineTo(sx + 3.5, sy + 3.5);
          ctx.moveTo(sx - 3.5, sy + 3.5);
          ctx.lineTo(sx + 3.5, sy - 3.5);
        }
      }
      ctx.stroke();
    });
  }
  // Raster am Zeiger (nur bei ausgeschaltetem Raster) und erworbene Spurpunkte
  drawLocalGrid(c, paint);
  drawAcquired(c, paint);
  // Zeiger ruhig oder schnell: Beschriftungen blenden bei schneller Bewegung aus und in Ruhe wieder ein
  const speed = t - c.ptrT < 90 ? c.ptrSpeed : 0;
  const calmTarget = speed < CALM_V ? 1 : 0;
  c.labelA = instant ? calmTarget : approach(c.labelA, calmTarget, dt, 55);
  if (Math.abs(c.labelA - calmTarget) > 0.01) fx = true;
  else c.labelA = calmTarget;
  if (t - c.ptrT < 140) fx = true;
  // Fang-Marke und Fadenkreuz: ohne Glättung, genau dort, wo der Kern fängt (Gleiten wirkt als Verzug hinter dem Zeiger)
  const crossOn = c.crosshairShown(t);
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
      const d = deltaOf(c);
      const calm = c.labelA;
      const label = info?.label ?? "";
      // Leitung: Fangart, Länge und Winkel stehen in einer Zeile (ruhiger als drei); der Versatz Δx/Δy entfällt, Länge und Winkel sagen dasselbe
      if (c.offSheet) {
        drawReadout(c, ctx, x, y, [{ t: OFF_SHEET, a: 1 }]);
      } else if (c.tool === "line" && c.hint) {
        drawReadout(c, ctx, x, y, [{ t: label ? `${label}, ${c.hint}` : c.hint, a: 0.55 + 0.45 * calm }]);
      } else {
        drawReadout(c, ctx, x, y, [
          { t: label, a: label ? calm : 0 },
          { t: c.hint, a: c.hint ? 0.55 + 0.45 * calm : 0 },
          { t: d ? `Δx ${num1(d[0])}  Δy ${num1(d[1])}` : "", a: d ? 0.55 + 0.45 * calm : 0 },
        ]);
      }
    });
  } else {
    c.snapShown = null;
    // Werkzeug ohne Fangpunkt (oder noch keine Antwort): das Fadenkreuz steht am Zeiger
    if (crossOn && c.ptrPx) drawCrosshair(c, ctx, c.ptrPx.x, c.ptrPx.y);
    // Verschieben im Auswahl-Werkzeug: der Versatz steht neben dem Zeiger
    const d = c.drag && c.dragPage >= 0 && c.ptrPx ? deltaOf(c) : null;
    if (d && c.ptrPx && (d[0] !== 0 || d[1] !== 0)) {
      const px = c.ptrPx;
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      drawReadout(c, ctx, px.x, px.y, [c.offSheet ? { t: OFF_SHEET, a: 1 } : { t: `Δx ${num1(d[0])}  Δy ${num1(d[1])}`, a: 0.55 + 0.45 * c.labelA }]);
    } else if (c.hoverText && c.ptrPx && c.tool === "select" && !c.sim.active && !c.drag && hoverA > 0.02) {
      // Hover: eine Zeile Auskunft zum Objekt unter dem Zeiger (Leitung: Länge; Gerät: Kennzeichen, belegte Anschlüsse)
      ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      drawReadout(c, ctx, c.ptrPx.x, c.ptrPx.y, [{ t: c.hoverText, a: hoverA * (0.55 + 0.45 * c.labelA) }]);
    }
  }
  // Zeiger über einem anderen Blatt als dem der letzten Antwort (oder Blatt noch nicht geladen): Fadenkreuz am Zeiger, der Windows-Zeiger ist aus
  if (snapBranch && crossOn && !crossDone && c.ptrPx) drawCrosshair(c, ctx, c.ptrPx.x, c.ptrPx.y);
  c.updateCursor(t);
  // Sprungziel: ein Rahmen, der 1,2 s lang abklingt (startet, sobald das Blatt gezeichnet werden kann)
  if (c.flash) {
    const f = c.flash;
    const now = performance.now();
    if (f.t0 < 0 && c.pages.find((q) => q.info.num === f.page)?.data) f.t0 = now;
    const e = f.t0 < 0 ? 0 : (now - f.t0) / 1200;
    if (e >= 1 || (f.t0 < 0 && now - f.born > 5000)) c.flash = null;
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
  // Zeiger der Agenten: über allem anderen; solange sie sich bewegen, zeichnet jedes Bild neu
  if (c.agentPtrs.any) {
    const place = (num: number): Place | null => {
      const s = slots.find((q) => q.num === num);
      const p = c.pages.find((q) => q.info.num === num);
      if (!s || !p) return null;
      const top = s.top - c.scrollY;
      return { zoom: c.zoom, ox: s.left, oy: top, paperH: p.info.paper[3], on: top < c.vh && top + s.h > 0 };
    };
    if (c.agentPtrs.draw(ctx, c.dpr, place, c.vw, c.vh, c.theme.font, performance.now())) {
      c.overDirty = true;
      c.kick();
    }
  }
  c.cabinet.draw(ctx, (n, f) => {
    const s = slots.find((q) => q.num === n);
    const p = c.pages.find((q) => q.info.num === n);
    if (s && p) f({ zoom: c.zoom, ox: s.left, oy: s.top - c.scrollY, paperH: p.info.paper[3], dpr: c.dpr });
  });
  const done = performance.now();
  pushCapped(c.metrics.overlayMs, done - t);
  // Zeit vom Zeigerereignis bis zum Overlay mit der Antwort des Kerns
  if (c.pendingStamp) {
    c.perf.pointer.push(done - c.pendingStamp);
    c.pendingStamp = 0;
  }
  if (fx) {
    c.overDirty = true;
    c.kick();
  } else c.fx.reset();
}
