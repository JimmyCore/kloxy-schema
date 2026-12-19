// Bild-Zwischenspeicher je Blatt und Stand mit Pixelbudget (das am längsten ungenutzte Bild fliegt zuerst raus).

/** Pixelbudget aller zwischengespeicherten Blattbilder */
export const CACHE_PX = 24_000_000;
export const SIM_CACHE_PX = CACHE_PX / 2;

/** Oversized sheets bypass the full-page bitmap. Keep the canvas within the texture and cache budgets. */
export const fitsPageBitmap = (width: number, height: number, budget = CACHE_PX) =>
  width <= 8192 && height <= 8192 && Math.ceil(width) * Math.ceil(height) <= budget;

export interface Cached {
  key: string;
  canvas: OffscreenCanvas;
  zoom: number;
  px: number;
  used: number;
}

export class PageCache {
  private readonly budget: number;

  constructor(budget = CACHE_PX) {
    this.budget = budget;
  }

  private map = new Map<number, Cached>();
  /** Summe der Pixel aller Bilder */
  px = 0;
  private useCounter = 0;

  /** Bild des Blatts, wenn es zum Stand `gen` und zu den verborgenen Objekten `hidden` gehört. */
  lookup(num: number, gen: number, hidden: string): Cached | undefined {
    const c = this.map.get(num);
    if (!c) return undefined;
    if (!c.key.startsWith(`${gen}|`) || !c.key.endsWith(`|${hidden}`)) return undefined;
    c.used = ++this.useCounter;
    return c;
  }

  /** Irgendein Bild des Blatts, auch eines anderen Stands. */
  any(num: number): Cached | undefined {
    return this.map.get(num);
  }

  store(num: number, key: string, canvas: OffscreenCanvas, zoom: number) {
    const old = this.map.get(num);
    if (old) this.px -= old.px;
    const px = canvas.width * canvas.height;
    this.map.set(num, { key, canvas, zoom, px, used: ++this.useCounter });
    this.px += px;
    while (this.px > this.budget && this.map.size > 1) {
      let lru: [number, Cached] | null = null;
      for (const e of this.map) if (!lru || e[1].used < lru[1].used) lru = e;
      if (!lru) break;
      this.map.delete(lru[0]);
      this.px -= lru[1].px;
    }
  }

  /** Bild des Blatts verwerfen. */
  drop(num: number) {
    const old = this.map.get(num);
    if (!old) return;
    this.px -= old.px;
    this.map.delete(num);
  }

  clear() {
    this.map.clear();
    this.px = 0;
  }
}

// The wire size bounds retained payload, not the JS heap. An item limit also covers tiny sheets.
// Never evict a visible sheet or a pending navigation target just loaded outside the viewport.
export class ResidentPages {
  private readonly sizes = new Map<number, number>();
  private bytes = 0;
  private readonly maxPages: number;
  private readonly maxBytes: number;

  constructor(maxPages = 12, maxBytes = 12 * 1024 * 1024) {
    this.maxPages = maxPages;
    this.maxBytes = maxBytes;
  }

  touch(num: number) {
    const size = this.sizes.get(num);
    if (size === undefined) return;
    this.sizes.delete(num);
    this.sizes.set(num, size);
  }

  drop(num: number) {
    this.bytes -= this.sizes.get(num) ?? 0;
    this.sizes.delete(num);
  }

  add(num: number, size: number, visible: () => Set<number>): number[] {
    this.drop(num);
    this.sizes.set(num, size);
    this.bytes += size;
    if (this.sizes.size <= this.maxPages && this.bytes <= this.maxBytes) return [];
    const pinned = visible();
    const evicted: number[] = [];
    for (const key of this.sizes.keys()) {
      if (key === num || pinned.has(key)) continue;
      this.drop(key);
      evicted.push(key);
      if (this.sizes.size <= this.maxPages && this.bytes <= this.maxBytes) break;
    }
    return evicted;
  }
}
