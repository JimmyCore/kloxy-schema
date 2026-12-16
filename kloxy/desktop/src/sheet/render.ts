// Zeichnet die Zeichenliste eines Blatts in einen Canvas 2D.
// Regeln wie `msedit/src/sheet/canvas.rs` (Strich-Mindestbreite, Textlage, Schriftzuordnung).

import type { ImageItem, Item, PageData, PathItem, TextItem } from "./decode";

type Ctx = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

/** Blatt → Bildschirm: Blattpunkt (0, Papierhöhe) liegt bei (ox, oy) logischen Pixeln; zoom = Pixel je Punkt. */
export interface Cam {
  zoom: number;
  ox: number;
  oy: number;
  paperH: number;
  dpr: number;
}

/** Aussehen des Blatts: Papierfarbe und Umrechnung der Blattfarben (dunkles Blatt). */
export interface Look {
  paper: string;
  map?: (css: string) => string;
}

export const LIGHT_LOOK: Look = { paper: "#ffffff" };

/** Umrechnung der Blattfarben auf ein dunkles Blatt: Zahlen für Farbige (Helligkeit und Sättigung); Grautöne laufen zwischen Papier und Tinte. */
export interface Tone {
  /** hellste und dunkelste Helligkeit (HSL) einer farbigen Linie */
  lMin: number;
  lMax: number;
  /** höchste Sättigung */
  sMax: number;
  /** Farbige Linien werden so weit aufgehellt, bis sie dieses Kontrastverhältnis zum Papier erreichen (fehlt: wie früher, ohne) */
  minContrast?: number;
}

export const DEFAULT_TONE: Tone = { lMin: 0.58, lMax: 0.8, sMax: 0.85 };

/**
 * Dunkles Blatt wie msedit `ink_dark`: Graustufen zwischen Papier und Tinte gespiegelt, Farben behalten den Farbton.
 * Die Abbildung merkt sich jede Farbe einmal (Zwischenspeicher je Aufruf), damit das Zeichnen nichts neu rechnet.
 */
export function inkLook(paper: [number, number, number], ink: [number, number, number], tone: Tone | null = DEFAULT_TONE): Look {
  const cache = new Map<string, string>();
  const lerp = (a: number, b: number, t: number) => Math.round(Math.min(255, Math.max(0, a + (b - a) * t)));
  const lin = (v: number) => (v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4));
  const lumOf = (r: number, g: number, b: number) => 0.2126 * lin(r / 255) + 0.7152 * lin(g / 255) + 0.0722 * lin(b / 255);
  const paperLum = lumOf(paper[0], paper[1], paper[2]);
  const hsl = (h: number, s2: number, l2: number): [number, number, number] => {
    const c = (1 - Math.abs(2 * l2 - 1)) * s2;
    const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
    const mm = l2 - c / 2;
    const seg = Math.floor(h / 60);
    const [r1, g1, b1] = seg === 0 ? [c, x, 0] : seg === 1 ? [x, c, 0] : seg === 2 ? [0, c, x] : seg === 3 ? [0, x, c] : seg === 4 ? [x, 0, c] : [c, 0, x];
    const to = (v: number) => Math.round(Math.min(255, Math.max(0, (v + mm) * 255)));
    return [to(r1), to(g1), to(b1)];
  };
  const map = (css: string): string => {
    const hit = cache.get(css);
    if (hit) return hit;
    const m = /rgba?\((\d+),\s*(\d+),\s*(\d+)/.exec(css);
    if (!m) return css;
    const [r, g, b] = [+m[1] / 255, +m[2] / 255, +m[3] / 255];
    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    const l = (max + min) / 2;
    const d = max - min;
    const s = d < 1e-6 ? 0 : d / Math.max(1e-6, 1 - Math.abs(2 * l - 1));
    let out: string;
    if (s < 0.18) {
      const t = 1 - l;
      out = `rgb(${lerp(paper[0], ink[0], t)},${lerp(paper[1], ink[1], t)},${lerp(paper[2], ink[2], t)})`;
    } else if (!tone) {
      // On light paper only remap neutral strokes. Preserve already coloured conductors.
      out = css;
    } else {
      let h = d < 1e-6 ? 0 : max === r ? (((g - b) / d) % 6 + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
      h *= 60;
      let l2 = Math.min(tone.lMax, Math.max(tone.lMin, 1 - l));
      const s2 = Math.min(s, tone.sMax);
      let rgb = hsl(h, s2, l2);
      if (tone.minContrast) {
        // dunkle Farbtöne (Blau) brauchen mehr Helligkeit, um sich vom Papier abzuheben
        while (l2 < 0.92 && (lumOf(rgb[0], rgb[1], rgb[2]) + 0.05) / (paperLum + 0.05) < tone.minContrast) {
          l2 += 0.02;
          rgb = hsl(h, s2, l2);
        }
      }
      out = `rgb(${rgb[0]},${rgb[1]},${rgb[2]})`;
    }
    cache.set(css, out);
    return out;
  };
  return { paper: `rgb(${paper[0]},${paper[1]},${paper[2]})`, map };
}

/** Dunkles Blatt mit den Vorgaben von früher (Leitwarte). */
export function darkLook(paper: [number, number, number], ink: [number, number, number]): Look {
  return inkLook(paper, ink);
}

export interface DrawOpts {
  /** Farbumrechnung des Blatts */
  map?: (css: string) => string;
  /** diese Objekte weglassen (z. B. während sie gezogen werden) */
  hidden?: Set<number>;
  /** nur diese Objekte zeichnen */
  only?: Set<number>;
  /** alle Farben ersetzen (Auswahl, Hover) */
  tint?: string;
  /** Versatz in Blatteinheiten */
  offset?: [number, number];
  /** nur Striche, um so viele Bildschirmpixel breiter (Schein hinter der Auswahl); Füllungen, Texte und Bilder entfallen */
  halo?: number;
}

function fontFamily(font: string, bold: boolean, italic: boolean): string {
  const l = font.toLowerCase();
  let fam = "Arial";
  if (l.includes("narrow")) fam = "'Arial Narrow', Arial";
  else if (l.includes("courier") || l.includes("menlo") || l.includes("monaco")) fam = "'Courier New', monospace";
  else if (l.includes("times") || l.includes("palatino")) fam = "'Times New Roman', serif";
  return `${italic ? "italic " : ""}${bold ? "bold " : ""}PXpx ${fam}`;
}

function pathTransform(ctx: Ctx, cam: Cam, off: [number, number]) {
  const k = cam.dpr * cam.zoom;
  ctx.setTransform(k, 0, 0, -k, cam.dpr * (cam.ox + off[0] * cam.zoom), cam.dpr * (cam.oy + (cam.paperH - off[1]) * cam.zoom));
}

function addPath(ctx: Ctx, it: PathItem) {
  const p = it.pts;
  if (p.length < 2) return;
  ctx.moveTo(p[0], p[1]);
  if (p.length === 2) {
    // einzelner Punkt
    ctx.lineTo(p[0] + 0.01, p[1]);
    return;
  }
  for (let i = 2; i < p.length; i += 2) ctx.lineTo(p[i], p[i + 1]);
  if (it.closed) ctx.closePath();
}

/** Zeichnet Einträge; liefert die Zahl gezeichneter Einträge. */
export function drawItems(ctx: Ctx, items: Item[], cam: Cam, opts: DrawOpts = {}): number {
  const off = opts.offset ?? [0, 0];
  const tint = opts.tint;
  const halo = opts.halo ?? 0;
  const map = opts.map ?? ((c: string) => c);
  const minPx = tint ? 1.5 : 0.6;
  let drawn = 0;
  let batchWidth = 0, batchColor = "", batchDash = "";
  let batchOpen = false;
  let lastFont = "";
  const flush = () => {
    if (batchOpen) {
      ctx.stroke();
      batchOpen = false;
    }
  };
  ctx.lineJoin = "round";
  ctx.lineCap = "butt";
  // die Deckkraft des Aufrufers (Einblenden im Overlay) bleibt erhalten
  const a0 = ctx.globalAlpha;
  pathTransform(ctx, cam, off);
  let inPathMode = true;
  for (const it of items) {
    if (opts.hidden && opts.hidden.has(it.obj)) continue;
    if (opts.only && !opts.only.has(it.obj)) continue;
    if (halo && (it.k !== 0 || !it.stroke)) continue;
    drawn++;
    if (it.k === 0) {
      if (!inPathMode) {
        pathTransform(ctx, cam, off);
        inPathMode = true;
      }
      if (it.fill && !halo && it.pts.length >= 6) {
        flush();
        ctx.beginPath();
        addPath(ctx, it);
        ctx.fillStyle = it.fill.pattern ? map("rgb(215,215,215)") : tint && !it.fill.light ? tint : map(it.fill.color);
        ctx.fill();
      }
      if (it.stroke) {
        const w = Math.max(it.stroke.width, minPx / cam.zoom) + halo / cam.zoom;
        const color = tint ?? map(it.stroke.color);
        const dash = it.stroke.dash.length ? it.stroke.dash.join(",") : "";
        if (!batchOpen || batchWidth !== w || batchColor !== color || batchDash !== dash) {
          flush();
          ctx.lineWidth = w;
          ctx.strokeStyle = color;
          ctx.setLineDash(it.stroke.dash);
          batchWidth = w;
          batchColor = color;
          batchDash = dash;
          ctx.beginPath();
          batchOpen = true;
        }
        addPath(ctx, it);
      }
    } else {
      flush();
      inPathMode = false;
      if (it.k === 1) lastFont = drawText(ctx, it, cam, off, tint ?? (opts.map ? map(it.color) : undefined), lastFont);
      else if (it.k === 2) drawPlaceholder(ctx, it.rect, it.label, cam, off, tint);
      else if (it.bitmap) {
        const [x, y, w, h] = it.rect;
        const sx = cam.ox + (x + off[0]) * cam.zoom;
        const sy = cam.oy + (cam.paperH - (y + h + off[1])) * cam.zoom;
        ctx.setTransform(cam.dpr, 0, 0, cam.dpr, 0, 0);
        ctx.globalAlpha = a0 * (tint ? 0.6 : 1);
        ctx.drawImage(opts.map ? themedImage(it, opts.map) : it.bitmap, sx, sy, w * cam.zoom, h * cam.zoom);
        ctx.globalAlpha = a0;
      }
    }
  }
  flush();
  ctx.setLineDash([]);
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  return drawn;
}

/** Umgefärbte Bilder je Farbumrechnung (dunkles Blatt), einmal gerechnet. */
const themed = new WeakMap<ImageItem, { map: (css: string) => string; img: OffscreenCanvas }>();

/**
 * Bild für ein umgefärbtes Blatt: Grautöne wie Linien und Schrift (Schwarz wird zur Tinte, Weiss zum Papier), Farben bleiben
 * (ein rotes Logo bleibt rot). Sonst wäre schwarze Schrift in einem Bild auf dem dunklen Blatt unsichtbar.
 */
function themedImage(it: ImageItem, map: (css: string) => string): OffscreenCanvas {
  const hit = themed.get(it);
  if (hit && hit.map === map) return hit.img;
  const rgb = (css: string) => (/rgba?\((\d+),\s*(\d+),\s*(\d+)/.exec(css) ?? [0, 0, 0, 0]).slice(1, 4).map(Number);
  const paper = rgb(map("rgb(255,255,255)"));
  const ink = rgb(map("rgb(0,0,0)"));
  const src = it.data.data;
  const out = new Uint8ClampedArray(src.length);
  for (let i = 0; i < src.length; i += 4) {
    const r = src[i], g = src[i + 1], b = src[i + 2];
    const max = Math.max(r, g, b), min = Math.min(r, g, b);
    const l = (max + min) / 510;
    const d = (max - min) / 255;
    const s = d < 1e-6 ? 0 : d / Math.max(1e-6, 1 - Math.abs(2 * l - 1));
    if (s < 0.18) {
      const t = 1 - l;
      out[i] = paper[0] + (ink[0] - paper[0]) * t;
      out[i + 1] = paper[1] + (ink[1] - paper[1]) * t;
      out[i + 2] = paper[2] + (ink[2] - paper[2]) * t;
    } else {
      out[i] = r;
      out[i + 1] = g;
      out[i + 2] = b;
    }
    out[i + 3] = src[i + 3];
  }
  const img = new OffscreenCanvas(it.data.width, it.data.height);
  img.getContext("2d")!.putImageData(new ImageData(out, it.data.width, it.data.height), 0, 0);
  themed.set(it, { map, img });
  return img;
}

function drawText(ctx: Ctx, it: TextItem, cam: Cam, off: [number, number], tint: string | undefined, lastFont: string): string {
  const z = cam.zoom;
  const px = it.size * z;
  if (px < 2) return lastFont;
  const font = fontFamily(it.font, it.bold, it.italic).replace("PX", px.toFixed(2));
  if (font !== lastFont) ctx.font = font;
  // EWF `tkern`: Abstand je Zeichen als Bruchteil der Schriftgrösse
  const spacing = it.kern ? `${(it.kern * px).toFixed(2)}px` : "0px";
  if (ctx.letterSpacing !== spacing) ctx.letterSpacing = spacing;
  ctx.fillStyle = tint ?? it.color;
  ctx.textBaseline = "top";
  const lh = it.size * Math.max(it.line, 1) * 1.15;
  const th = (it.rotate * Math.PI) / 180;
  const s = Math.sin(th);
  const c = Math.cos(th);
  const lines = it.text.split("\n");
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    if (!l) continue;
    const gw = ctx.measureText(l).width / z;
    const xoff = it.just === 1 ? (Math.abs(it.w) - gw) / 2 : it.just === 2 ? Math.abs(it.w) - gw : 0;
    const lx = xoff;
    const ly = it.h - i * lh + it.size * 0.1;
    const rx = it.ox + lx * c - ly * s + off[0];
    const ry = it.oy + lx * s + ly * c + off[1];
    const sx = cam.ox + rx * z;
    const sy = cam.oy + (cam.paperH - ry) * z;
    ctx.setTransform(cam.dpr, 0, 0, cam.dpr, cam.dpr * sx, cam.dpr * sy);
    if (th !== 0) ctx.rotate(-th);
    ctx.fillText(l, 0, 0);
  }
  return font;
}

function drawPlaceholder(ctx: Ctx, rect: [number, number, number, number], label: string, cam: Cam, off: [number, number], tint?: string) {
  const [x, y, w, h] = rect;
  const sx = cam.ox + (x + off[0]) * cam.zoom;
  const sy = cam.oy + (cam.paperH - (y + h + off[1])) * cam.zoom;
  ctx.setTransform(cam.dpr, 0, 0, cam.dpr, 0, 0);
  ctx.strokeStyle = tint ?? "rgb(150,150,150)";
  ctx.lineWidth = 1;
  ctx.setLineDash([]);
  ctx.strokeRect(sx, sy, w * cam.zoom, h * cam.zoom);
  ctx.fillStyle = "rgb(140,140,140)";
  ctx.font = "12px Arial";
  ctx.textBaseline = "top";
  ctx.fillText(label, sx + 4, sy + 4);
}

/** Ganzes Blatt in eine eigene Bitmap (Zwischenspeicher je Blatt und Stand). */
export function renderPage(page: PageData, zoom: number, dpr: number, hidden?: Set<number>, look: Look = LIGHT_LOOK): { canvas: OffscreenCanvas; ms: number } {
  const t = performance.now();
  const [, , pw, ph] = page.paper;
  const canvas = new OffscreenCanvas(Math.max(1, Math.ceil(pw * zoom * dpr)), Math.max(1, Math.ceil(ph * zoom * dpr)));
  const ctx = canvas.getContext("2d", { alpha: false })!;
  ctx.fillStyle = look.paper;
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  drawItems(ctx, page.items, { zoom, ox: 0, oy: 0, paperH: ph, dpr }, { hidden, map: look.map });
  return { canvas, ms: performance.now() - t };
}
