// Mini-Bild einer Blatt-Design für die Kacheln der Einstellungen: aus den Farben der Vorlage gezeichnet, nicht aus einem Bild.
// Papier, Gitter mit Hauptraster, Hauptstrom mit Schütz, ein Vorschlag der KI (grün), eine farbige Leitung (rot der Datei,
// auf die Vorlage abgebildet), eine gewählte Leitung mit Schein, Fang-Spur mit Fangmarke und die Vorschau der Leitung.

import { lookOf, resolveSheetTheme, type SheetTheme } from "./sheetTheme";

/** Grösse des Mini-Bilds in logischen Pixeln. */
export const PREVIEW_W = 176;
export const PREVIEW_H = 96;

export function drawThemePreview(ctx: CanvasRenderingContext2D, def: SheetTheme, o: { major: boolean; every?: number | null; glow: boolean | null; scale?: number }) {
  const k = o.scale ?? 1;
  const pal = resolveSheetTheme(def, { major: o.major, every: o.every, glow: o.glow, font: "sans-serif" });
  const look = lookOf(def);
  const ink = look.map ? look.map("rgb(0,0,0)") : "rgb(0,0,0)";
  const red = look.map ? look.map("rgb(210,35,35)") : "rgb(210,35,35)";
  const W = PREVIEW_W, H = PREVIEW_H;
  ctx.save();
  ctx.setTransform(k, 0, 0, k, 0, 0);
  ctx.fillStyle = look.paper;
  ctx.fillRect(0, 0, W, H);
  // Gitter: Linien alle 8 Pixel, Hauptlinien jede n-te
  const step = 8;
  const every = pal.grid.majorOn ? pal.grid.every : 0;
  for (const major of [false, true]) {
    ctx.strokeStyle = major ? pal.grid.major.line : pal.grid.fine.line;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let i = 0; i * step <= W; i++) {
      if ((every > 1 && i % every === 0) !== major) continue;
      const x = i * step + 0.5;
      ctx.moveTo(x, 0);
      ctx.lineTo(x, H);
    }
    for (let j = 0; j * step <= H; j++) {
      if ((every > 1 && j % every === 0) !== major) continue;
      const y = j * step + 0.5;
      ctx.moveTo(0, y);
      ctx.lineTo(W, y);
    }
    ctx.stroke();
  }
  ctx.lineJoin = "round";
  const line = (pts: [number, number][], color: string, w = 1.5, dash: number[] = []) => {
    ctx.strokeStyle = color;
    ctx.lineWidth = w;
    ctx.setLineDash(dash);
    ctx.beginPath();
    pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
    ctx.stroke();
    ctx.setLineDash([]);
  };
  const contactor = (x: number, color: string, w = 1.5) => {
    ctx.strokeStyle = color;
    ctx.lineWidth = w;
    ctx.strokeRect(x - 6, 38.5, 12, 14);
    line([[x - 3, 52.5], [x + 3, 38.5]], color, w);
  };
  // Hauptstrom: Sammelschiene, Abgang mit Schütz und Klemme
  line([[12, 22], [W - 12, 22]], ink, 2);
  line([[40, 22], [40, 38.5]], ink);
  line([[40, 52.5], [40, 62]], ink);
  contactor(40, ink);
  ctx.strokeStyle = ink;
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.arc(40, 64.5, 2.5, 0, Math.PI * 2);
  ctx.stroke();
  // Vorschlag der KI
  line([[80, 22], [80, 62]], pal.ai, 1.5, [4, 3]);
  // farbige Leitung der Datei
  line([[112, 22], [112, 62]], red, 1.5);
  // gewählte Leitung mit Schein
  const sx = 144;
  ctx.setLineDash([]);
  ctx.lineCap = "round";
  line([[sx, 22], [sx, 38.5]], pal.selHalo, 7);
  line([[sx, 52.5], [sx, 62]], pal.selHalo, 7);
  ctx.lineCap = "butt";
  if (pal.glow > 0) {
    ctx.shadowColor = pal.sel;
    ctx.shadowBlur = pal.glow * k;
  }
  line([[sx, 22], [sx, 38.5]], pal.sel, 1.5);
  line([[sx, 52.5], [sx, 62]], pal.sel, 1.5);
  contactor(sx, pal.sel);
  ctx.shadowBlur = 0;
  ctx.shadowColor = "rgba(0,0,0,0)";
  // Fang-Spur, Fangmarke und Vorschau der Leitung
  if (pal.glow > 0) {
    ctx.shadowColor = pal.track.color;
    ctx.shadowBlur = pal.glow * k;
  }
  line([[16, 82.5], [120, 82.5]], pal.track.color, pal.track.width, pal.track.dash);
  ctx.shadowBlur = 0;
  ctx.shadowColor = "rgba(0,0,0,0)";
  line([[120, 82.5], [162, 82.5]], pal.preview, 1.5);
  ctx.strokeStyle = pal.snap;
  ctx.lineWidth = 1.5;
  ctx.strokeRect(120 - 3.5, 82.5 - 3.5, 7, 7);
  ctx.restore();
}
