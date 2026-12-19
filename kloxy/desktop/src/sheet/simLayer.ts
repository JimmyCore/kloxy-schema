// Schema eingeschaltet (Simulation): Färbung der Blätter nach Spannung, Gerätezustand und Kurzschlüssen.

import type { SimPage, SimView } from "../check/ipc";
import type { Item, PageData } from "./decode";
import { PageCache, SIM_CACHE_PX } from "./pageCache";
import type { Look } from "./render";

export interface SimEntry {
  page: SimPage;
  data: PageData | null;
  shortPaths: Extract<Item, { k: 0 }>[];
  groups: { color: string; focus: boolean; items: Item[] }[];
  devices: { color: string; items: Item[] }[];
}

export class SimLayer {
  /** Schema eingeschaltet: Klicks bedienen Geräte oder wählen ein Potential, die Blätter zeigen die Spannungen */
  active = false;
  focusOn = false;
  /** Kurzschlüsse je Blatt: Objektnummern der Leitungen (nur wenn der Kern sie meldet) */
  shorts = new Map<number, Set<number>>();
  // Transparent simulation pages share a quarter of the regular page budget.
  readonly cache = new PageCache(SIM_CACHE_PX);
  private palette = new Map<string, string>();
  private mappedLook?: Look;
  private pages = new Map<number, SimEntry>();

  /** Färbung der Blätter setzen (`null` oder ausgeschaltet: keine). */
  set(v: SimView | null) {
    this.active = !!v?.on;
    this.focusOn = !!v?.on && !!v.focus;
    this.pages.clear();
    this.cache.clear();
    this.palette.clear();
    this.shorts.clear();
    if (v?.on) for (const k of v.shorts ?? []) {
      for (const sp of k?.pages ?? []) {
        if (!Array.isArray(sp.objs) || !sp.objs.length) continue;
        const set = this.shorts.get(sp.page) ?? new Set<number>();
        for (const o of sp.objs) set.add(o);
        this.shorts.set(sp.page, set);
      }
    }
    if (v?.on) for (const p of v.pages) this.pages.set(p.page, { page: p, data: null, shortPaths: [], groups: [], devices: [] });
  }

  drop(num: number) {
    this.cache.drop(num);
    const entry = this.pages.get(num);
    if (entry) this.pages.set(num, { page: entry.page, data: null, shortPaths: [], groups: [], devices: [] });
  }

  /** Gruppen eines Blatts für die Färbung: je Potential und je Gerätezustand die Zeichenelemente, einmal gebaut je Stand. */
  entry(num: number, data: PageData) {
    const e = this.pages.get(num);
    if (!e) return null;
    if (e.data !== data) {
      this.cache.drop(num);
      const wireOf = new Map<number, number>();
      e.page.wires.forEach((g, i) => g.objs.forEach((o) => wireOf.set(o, i)));
      const devOf = new Map<number, number>();
      e.page.devices.forEach((g, i) => g.objs.forEach((o) => devOf.set(o, i)));
      e.groups = e.page.wires.map((g) => ({ color: g.color, focus: g.focus, items: [] as Item[] }));
      e.devices = e.page.devices.map((g) => ({ color: g.color, items: [] as Item[] }));
      const shorts = this.shorts.get(num);
      e.shortPaths = [];
      for (const it of data.items) {
        if (shorts && it.k === 0 && it.pts.length >= 4 && shorts.has(it.obj)) e.shortPaths.push(it);
        const w = wireOf.get(it.obj);
        if (w !== undefined) e.groups[w].items.push(it);
        const d = devOf.get(it.obj);
        if (d !== undefined) e.devices[d].items.push(it);
      }
      e.data = data;
    }
    return e;
  }

  /** Farbe der Spannung, auf das dunkle Blatt umgerechnet. */
  css(hex: string, look: Look): string {
    if (look !== this.mappedLook) {
      this.mappedLook = look;
      this.palette.clear();
    }
    const cached = this.palette.get(hex);
    if (cached) return cached;
    const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
    const rgb = m ? `rgb(${parseInt(m[1], 16)},${parseInt(m[2], 16)},${parseInt(m[3], 16)})` : hex;
    const color = look.map ? look.map(rgb) : rgb;
    this.palette.set(hex, color);
    return color;
  }
}
