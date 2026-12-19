// Liest die Zeichenliste eines Blatts (Binärformat aus `src-tauri/src/wire.rs`).

export type Rgb = string; // "rgb(r,g,b)"

export interface PathItem {
  k: 0;
  obj: number;
  closed: boolean;
  pts: Float32Array; // x0 y0 x1 y1 … (Blatteinheiten, y nach oben)
  stroke: { width: number; color: Rgb; dash: number[] } | null;
  fill: { color: Rgb; pattern: boolean; light: boolean } | null;
}

export interface TextItem {
  k: 1;
  obj: number;
  ox: number;
  oy: number;
  w: number;
  h: number;
  size: number;
  line: number;
  rotate: number;
  just: number;
  bold: boolean;
  italic: boolean;
  color: Rgb;
  text: string;
  font: string;
  /** Zeichenabstand als Bruchteil der Schriftgrösse (EWF `tkern`, negativ = enger) */
  kern: number;
}

export interface PlaceholderItem {
  k: 2;
  obj: number;
  rect: [number, number, number, number];
  label: string;
}

export interface ImageItem {
  k: 3;
  obj: number;
  rect: [number, number, number, number];
  bitmap: ImageBitmap | null;
  data: ImageData;
}

export type Item = PathItem | TextItem | PlaceholderItem | ImageItem;

export interface PageData {
  paper: [number, number, number, number];
  frame: [number, number, number, number];
  zero: [number, number];
  grid: number;
  items: Item[];
  /** Rechenzeit im Kern (µs) */
  coreUs: number;
  bytes: number;
}

const utf8 = new TextDecoder();

export function decodePage(buf: ArrayBuffer): PageData {
  const dv = new DataView(buf);
  const u8 = new Uint8Array(buf);
  const end = buf.byteLength - 8;
  const coreUs = Number(dv.getBigUint64(end, true));
  let o = 0;
  const magic = utf8.decode(u8.subarray(0, 4));
  if (magic !== "MSP1") throw new Error("Unbekanntes Format: " + magic);
  o = 4;
  const f = () => {
    const v = dv.getFloat32(o, true);
    o += 4;
    return v;
  };
  const u32 = () => {
    const v = dv.getUint32(o, true);
    o += 4;
    return v;
  };
  const i32 = () => {
    const v = dv.getInt32(o, true);
    o += 4;
    return v;
  };
  const byte = () => u8[o++];
  const rgb = (): [number, number, number] => {
    const c: [number, number, number] = [u8[o], u8[o + 1], u8[o + 2]];
    o += 3;
    return c;
  };
  const css = (c: [number, number, number]) => `rgb(${c[0]},${c[1]},${c[2]})`;
  const str = () => {
    const n = u32();
    const s = utf8.decode(u8.subarray(o, o + n));
    o += n;
    return s;
  };
  const paper: [number, number, number, number] = [f(), f(), f(), f()];
  const frame: [number, number, number, number] = [f(), f(), f(), f()];
  const zero: [number, number] = [f(), f()];
  const grid = f();
  const n = u32();
  const items: Item[] = new Array(n);
  for (let i = 0; i < n; i++) {
    const kind = byte();
    const obj = i32();
    if (kind === 0) {
      const flags = byte();
      const np = u32();
      // Kopie, weil `o` nicht auf 4 Byte ausgerichtet sein muss
      const pts = new Float32Array(np * 2);
      for (let k = 0; k < np * 2; k++) pts[k] = dv.getFloat32(o + k * 4, true);
      o += np * 8;
      let stroke: PathItem["stroke"] = null;
      if (flags & 2) {
        const width = f();
        const color = css(rgb());
        const nd = byte();
        const dash: number[] = [];
        for (let k = 0; k < nd; k++) dash.push(f());
        stroke = { width, color, dash };
      }
      let fill: PathItem["fill"] = null;
      if (flags & 12) {
        const c = rgb();
        fill = { color: css(c), pattern: (flags & 8) !== 0, light: (c[0] + c[1] + c[2]) / 3 > 200 };
      }
      items[i] = { k: 0, obj, closed: (flags & 1) !== 0, pts, stroke, fill };
    } else if (kind === 1) {
      const ox = f(), oy = f(), w = f(), h = f(), size = f(), line = f(), rotate = f();
      const just = (byte() << 24) >> 24;
      const fl = byte();
      const color = css(rgb());
      const text = str();
      const font = str();
      const kern = f();
      items[i] = { k: 1, obj, ox, oy, w, h, size, line, rotate, just, bold: (fl & 1) !== 0, italic: (fl & 2) !== 0, color, text, font, kern };
    } else if (kind === 2) {
      const rect: [number, number, number, number] = [f(), f(), f(), f()];
      items[i] = { k: 2, obj, rect, label: str() };
    } else {
      const rect: [number, number, number, number] = [f(), f(), f(), f()];
      const w = u32(), h = u32();
      const px = new Uint8ClampedArray(buf.slice(o, o + w * h * 4));
      o += w * h * 4;
      items[i] = { k: 3, obj, rect, bitmap: null, data: new ImageData(px, w, h) };
    }
  }
  return { paper, frame, zero, grid, items, coreUs, bytes: buf.byteLength };
}

/** Bilder (Logos) einmal in GPU-taugliche Bitmaps umwandeln. */
export async function prepareImages(p: PageData): Promise<void> {
  const images: Promise<void>[] = [];
  for (const it of p.items) {
    if (it.k === 3 && !it.bitmap) images.push(createImageBitmap(it.data).then(bitmap => { it.bitmap = bitmap; }));
  }
  if (images.length) await Promise.all(images);
}
