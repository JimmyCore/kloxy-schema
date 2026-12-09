// Vorschaubilder der Symbole für den Symbol-Explorer: das Symbol selbst, in der Schriftfarbe der Oberfläche (hell und dunkel
// gleich gut lesbar), eingepasst in ein Quadrat. Jedes Bild wird einmal je Grösse gezeichnet und danach nur noch kopiert.

import { drawItems, type Item, type PageData } from "../sheet";
import { loadSymbol } from "./SymbolPicker";
import { onSymbolsChanged } from "./symbolCache";

const bitmaps = new Map<string, HTMLCanvasElement | null>();
const pending = new Map<string, Promise<HTMLCanvasElement | null>>();
onSymbolsChanged(() => {
  bitmaps.clear();
  pending.clear();
});
/** Höchstens so viele Bilder im Speicher (älteste fallen heraus); grosse Vorschauen nur wenige. */
const MAX_SMALL = 800;
const MAX_LARGE = 24;
/** Höchstens so viele Symbole gleichzeitig beim Kern anfragen (schnelles Scrollen staut sonst die Zeigereingaben dahinter). */
const MAX_LOADS = 4;
let loads = 0;
const waiting: (() => void)[] = [];

function limited<T>(job: () => Promise<T>): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const run = () => {
      loads++;
      job()
        .then(resolve, reject)
        .finally(() => {
          loads--;
          waiting.shift()?.();
        });
    };
    if (loads < MAX_LOADS) run();
    else waiting.push(run);
  });
}

function remember(key: string, bmp: HTMLCanvasElement | null, large: boolean) {
  bitmaps.set(key, bmp);
  const cap = large ? MAX_LARGE : MAX_SMALL;
  let n = 0;
  for (const k of bitmaps.keys()) if (k.includes("|L|") === large) n++;
  for (const k of bitmaps.keys()) {
    if (n <= cap) break;
    if (k.includes("|L|") === large) {
      bitmaps.delete(k);
      n--;
    }
  }
}

/** Schriftfarbe der Oberfläche (folgt dem Thema). */
function inkColor(): string {
  return getComputedStyle(document.documentElement).getPropertyValue("--ink").trim() || "#1b1e23";
}

/** Rahmen der Zeichnung: Linien (und auf Wunsch Texte); ohne Linien der Rahmen des Symbols. */
function bounds(d: PageData, items: Item[], withText: boolean): [number, number, number, number] {
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const it of items) {
    if (it.k === 0) {
      for (let i = 0; i + 1 < it.pts.length; i += 2) {
        x0 = Math.min(x0, it.pts[i]);
        x1 = Math.max(x1, it.pts[i]);
        y0 = Math.min(y0, it.pts[i + 1]);
        y1 = Math.max(y1, it.pts[i + 1]);
      }
    } else if (withText && it.k === 1 && it.text.trim()) {
      x0 = Math.min(x0, it.ox);
      x1 = Math.max(x1, it.ox + Math.abs(it.w));
      y0 = Math.min(y0, it.oy);
      y1 = Math.max(y1, it.oy + Math.abs(it.h));
    }
  }
  if (!Number.isFinite(x0)) {
    const [px, py, pw, ph] = d.paper;
    return [px, py, px + pw, py + ph];
  }
  return [x0, y0, x1, y1];
}

/** Abstand vom Einfügepunkt (Blatteinheiten), bis zu dem ein kleines Vorschaubild zeichnet. */
const NEAR = 100;

function paint(d: PageData, size: number, dpr: number, withText: boolean, ink: string): HTMLCanvasElement {
  const cv = document.createElement("canvas");
  cv.width = Math.round(size * dpr);
  cv.height = Math.round(size * dpr);
  const ctx = cv.getContext("2d")!;
  let items = withText ? d.items.filter((i) => i.k === 0 || i.k === 1) : d.items.filter((i) => i.k === 0);
  // kleine Bilder: nur der Teil um den Einfügepunkt. Weit entfernte Teile (Kontaktspiegel unter der Spule eines Schützes)
  // würden das Symbol sonst auf wenige Pixel verkleinern.
  if (size < 64) {
    const near = items.filter((i) => i.k !== 0 || i.pts.every((v) => Math.abs(v) <= NEAR));
    if (near.some((i) => i.k === 0)) items = near;
  }
  const [x0, y0, x1, y1] = bounds(d, items, withText);
  const w = Math.max(1, x1 - x0);
  const h = Math.max(1, y1 - y0);
  const pad = size >= 64 ? 10 : 3;
  // sehr kleine Symbole (Punkt, Pfeil) nicht ins Riesige aufblasen
  const zoom = Math.min((size - 2 * pad) / w, (size - 2 * pad) / h, size >= 64 ? 6 : 2.5);
  const ox = (size - w * zoom) / 2 - x0 * zoom;
  // Blattkoordinaten: y nach oben; `paperH` = obere Kante der Zeichnung
  const oy = (size - h * zoom) / 2;
  // helle Füllungen (der weisse Kreis einer Klemme, der auf dem Blatt die Leitung abdeckt) bleiben durchsichtig: auf der Zeile
  // gäbe es sonst eine weisse Scheibe
  drawItems(ctx, items, { zoom, ox, oy, paperH: y1, dpr }, { tint: ink, map: () => "rgba(0,0,0,0)" });
  return cv;
}

/** Vorschaubild eines Symbols (Quadrat `size` Bildschirmpixel); `null`, wenn es sich nicht laden lässt. */
export function symbolBitmap(id: string, size: number, withText = false): Promise<HTMLCanvasElement | null> {
  const dpr = window.devicePixelRatio || 1;
  const ink = inkColor();
  const large = size >= 64;
  const key = `${id}|${size}|${dpr}|${ink}|${withText ? 1 : 0}|${large ? "L" : "S"}|`;
  if (bitmaps.has(key)) return Promise.resolve(bitmaps.get(key)!);
  let p = pending.get(key);
  if (!p) {
    p = limited(() => loadSymbol(id)).then((d) => {
      const bmp = d ? paint(d, size, dpr, withText, ink) : null;
      // ein Ladefehler wird nicht gemerkt (beim nächsten Mal neu versuchen)
      if (bmp) remember(key, bmp, large);
      pending.delete(key);
      return bmp;
    });
    pending.set(key, p);
  }
  return p;
}

/** Bereits gezeichnetes Bild sofort (ohne auf das Laden zu warten), sonst `undefined`. */
export function symbolBitmapNow(id: string, size: number, withText = false): HTMLCanvasElement | null | undefined {
  const dpr = window.devicePixelRatio || 1;
  return bitmaps.get(`${id}|${size}|${dpr}|${inkColor()}|${withText ? 1 : 0}|${size >= 64 ? "L" : "S"}|`);
}

/** Bild in eine Leinwand der Zeile kopieren. */
export function blit(target: HTMLCanvasElement, bmp: HTMLCanvasElement | null) {
  if (target.width !== (bmp?.width ?? target.width) || target.height !== (bmp?.height ?? target.height)) {
    target.width = bmp!.width;
    target.height = bmp!.height;
  }
  const ctx = target.getContext("2d")!;
  ctx.clearRect(0, 0, target.width, target.height);
  if (bmp) ctx.drawImage(bmp, 0, 0);
}
