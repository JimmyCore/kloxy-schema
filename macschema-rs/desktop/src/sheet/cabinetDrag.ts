// Geräte der Schaltschrank-Ansicht mit der Maus ziehen (Vorbild: `msedit/src/sheet/cabinetui.rs`).
//
// Ein Klick wählt das Gerät samt Teilgeräten, Ziehen zeigt die Zielschiene und die Stelle zwischen den Geräten, Loslassen
// ändert die Reihenfolge der Schaltschrankliste (ein Rückgängig-Schritt im Kern, `cabinet_move`). Die Fachlogik (wo steht
// was, wohin fiele das Gerät) liegt im Kern (`mscore::cabinet`); diese Datei hält nur den Zustand der Maus und zeichnet.
//
// Anschluss an den `SheetController` (ein kleiner Haken, siehe Bericht): ein Objekt je Ansicht, vier Aufrufe
//   handle(kind, page, x, y)  in `pointer()` vor dem Senden an den Kern; `true` = das Ereignis gehört dem Ziehen
//   draw(ctx, paint)          am Ende von `drawOverlay()`
//   invalidate(changed)       in `refresh()` und beim Neuladen eines Blatts
//   cancel()                  in `cancel()` (Esc)

import type { Flags } from "../ipc";
import { cab, type CabGeo, type CabHit, type CabTarget } from "../ipc_cabinet";
import type { Cam } from "./render";

export interface CabinetDragHost {
  /** Blätter nach einer Änderung neu laden (`SheetController.refresh`) */
  refresh(changed: number[], gen: number): void;
  /** Flags, Meldung und Projektsicht nach einer Änderung nachführen */
  applied(r: { message: string; gen: number; flags: Flags; changed: number[] }): void;
  /** Meldung ohne Änderung (Fehler, „nicht ablegbar“) */
  say(message: string): void;
  /** Überlagerung neu zeichnen */
  redraw(): void;
  /** Farben des Themas (CSS-Farben) */
  colors(): { sel: string; hover: string; danger: string; label: string };
  /** Pixel je Blattpunkt */
  zoom(): number;
  /** Mauszeiger (`"grab"`, `"grabbing"`, `""`); darf fehlen */
  cursor?(c: string): void;
}

interface Drag {
  page: number;
  ort: string;
  master: number;
  tag: string;
  rect: [number, number, number, number];
  start: [number, number];
  cur: [number, number];
  moved: boolean;
}

type Rect = [number, number, number, number];

const union = (a: Rect, b: Rect): Rect => [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[2], b[2]), Math.max(a[3], b[3])];
const contains = (r: Rect, x: number, y: number, pad: number) => x >= r[0] - pad && x <= r[2] + pad && y >= r[1] - pad && y <= r[3] + pad;

/** Gerät (Hauptgerät, mit Teilgeräten) unter einem Punkt; Teilgeräte stehen neben dem Hauptgerät, geprüft werden die einzelnen Einträge. */
function hitAt(geo: CabGeo[], x: number, y: number): CabHit | null {
  for (const g of geo) {
    const d = g.devices.find((e) => contains(e.rect, x, y, 0.5));
    if (!d) continue;
    const rect = g.devices.filter((e) => e.master === d.master).map((e) => e.rect as Rect).reduce(union);
    return { ort: g.ort, master: d.master, tag: g.devices.find((e) => e.sym === d.master)?.tag ?? d.tag, rect };
  }
  return null;
}

export class CabinetDrag {
  private geo = new Map<number, CabGeo[] | "loading">();
  private hover: CabHit | null = null;
  private hoverPage = -1;
  private picked: { page: number; hit: CabHit } | null = null;
  private drag: Drag | null = null;
  private target: CabTarget | null = null;
  private asking = false;
  private again = false;
  /** letzte Mausposition auf einem Blatt (Blattpunkte) */
  private last: { page: number; x: number; y: number } | null = null;

  constructor(private host: CabinetDragHost) {}

  /** Geometrie eines Blatts: aus dem Zwischenspeicher, sonst im Hintergrund holen (bis dahin gibt es keine Geräte). */
  private geoOf(page: number): CabGeo[] {
    const g = this.geo.get(page);
    if (g === "loading") return [];
    if (g) return g;
    this.geo.set(page, "loading");
    void cab
      .geometry(page)
      .then((v) => this.geo.set(page, v))
      .catch(() => this.geo.set(page, []))
      .then(() => {
        this.reHover(page);
        this.host.redraw();
      });
    return [];
  }

  /** Geometrie ist (neu) da: Hover mit der letzten Mausposition auswerten, damit der Greifer ohne Mausbewegung erscheint. */
  private reHover(page: number) {
    const p = this.last;
    const geo = this.geo.get(page);
    if (!p || p.page !== page || this.drag || !Array.isArray(geo) || !geo.length) return;
    const over = hitAt(geo, p.x, p.y);
    if (over?.master === this.hover?.master && over?.ort === this.hover?.ort) return;
    this.hover = over;
    this.hoverPage = page;
    this.host.cursor?.(over ? "grab" : "");
  }

  /** Das Blatt hat sich geändert: Geometrie neu holen, Auswahl und Ziehen prüfen. */
  invalidate(changed?: number[]) {
    for (const p of changed ?? [...this.geo.keys()]) this.geo.delete(p);
    this.hover = null;
    if (this.picked && (!changed || changed.includes(this.picked.page))) this.picked = null;
    this.target = null;
    // gleich neu holen, wenn die Maus über einem Blatt steht: der Greifer erscheint nach dem Nachladen von selbst
    if (this.last && !this.drag && this.geo.get(this.last.page) === undefined) this.geoOf(this.last.page);
  }

  /** Esc: Ziehen abbrechen (die Auswahl bleibt). */
  cancel() {
    if (!this.drag) return;
    this.drag = null;
    this.target = null;
    this.host.cursor?.("");
    this.host.redraw();
  }

  /** Das Ziehen läuft: Zeiger und Tasten gehören ihm. */
  get active() {
    return this.drag !== null;
  }

  /** Mausereignis auf dem Blatt `page` an der Blattstelle (x, y). `true`: das Ereignis ist erledigt, der Kern bekommt es nicht. */
  handle(kind: "move" | "down" | "up" | "double", page: number, x: number, y: number): boolean {
    this.last = { page, x, y };
    const geo = this.geoOf(page);
    if (this.drag) {
      if (this.drag.page !== page) return true;
      if (kind === "move") {
        const d = this.drag;
        d.cur = [x, y];
        if (!d.moved && Math.hypot(x - d.start[0], y - d.start[1]) > 3 / this.host.zoom()) d.moved = true;
        if (d.moved) void this.ask();
        this.host.redraw();
      } else if (kind === "up") {
        void this.drop();
      }
      return true;
    }
    if (!geo.length) {
      if (this.hover) {
        this.hover = null;
        this.host.cursor?.("");
        this.host.redraw();
      }
      if (kind === "down" && this.picked) {
        this.picked = null;
        this.host.redraw();
      }
      return false;
    }
    const over = hitAt(geo, x, y);
    if (kind === "move") {
      if (over?.master !== this.hover?.master || over?.ort !== this.hover?.ort) {
        this.hover = over;
        this.hoverPage = page;
        this.host.cursor?.(over ? "grab" : "");
        this.host.redraw();
      }
      return over !== null;
    }
    if (kind === "down") {
      if (over) {
        this.picked = { page, hit: over };
        this.drag = { page, ort: over.ort, master: over.master, tag: over.tag, rect: over.rect, start: [x, y], cur: [x, y], moved: false };
        this.host.cursor?.("grabbing");
        this.host.redraw();
        return true;
      }
      if (this.picked) {
        this.picked = null;
        this.host.redraw();
      }
      return false;
    }
    return over !== null;
  }

  /** Ziel an der Zeigerstelle beim Kern erfragen; während einer Antwort läuft höchstens eine weitere Frage. */
  private async ask() {
    if (this.asking) {
      this.again = true;
      return;
    }
    this.asking = true;
    try {
      do {
        this.again = false;
        const d = this.drag;
        if (!d) break;
        const t = await cab.target(d.page, d.ort, d.master, d.cur[0], d.cur[1]).catch(() => null);
        if (this.drag === d) {
          this.target = t;
          this.host.redraw();
        }
      } while (this.again && this.drag);
    } finally {
      this.asking = false;
    }
  }

  private async drop() {
    const d = this.drag;
    this.drag = null;
    this.host.cursor?.(this.hover ? "grab" : "");
    if (!d) return;
    if (!d.moved) {
      this.target = null;
      this.host.redraw();
      return;
    }
    // das Ziel an der Stelle des Loslassens (die letzte Antwort kann etwas älter sein)
    const t = await cab.target(d.page, d.ort, d.master, d.cur[0], d.cur[1]).catch(() => null);
    this.target = null;
    this.host.redraw();
    if (!t) {
      this.host.say("Das Gerät lässt sich dort nicht ablegen (zu weit von einer Schiene).");
      return;
    }
    try {
      const r = await cab.move({ ort: d.ort, sym: d.master, mode: "at", rail: t.rail, index: t.index });
      this.host.applied(r);
      this.invalidate(r.changed);
      this.host.refresh(r.changed, r.gen);
    } catch (e) {
      this.host.say(String(e));
    }
  }

  /** Überlagerung: Gerät unter dem Zeiger, gewähltes Gerät, gezogenes Gerät mit Zielschiene und Einfügemarke. */
  draw(ctx: CanvasRenderingContext2D, paint: (page: number, f: (cam: Cam) => void) => void) {
    const col = this.host.colors();
    const box = (cam: Cam, r: Rect, off: [number, number], fill: number, line: string, width: number, dash: number[] = []) => {
      const x0 = cam.ox + (r[0] + off[0]) * cam.zoom;
      const x1 = cam.ox + (r[2] + off[0]) * cam.zoom;
      const y0 = cam.oy + (cam.paperH - (r[3] + off[1])) * cam.zoom;
      const y1 = cam.oy + (cam.paperH - (r[1] + off[1])) * cam.zoom;
      ctx.setTransform(cam.dpr, 0, 0, cam.dpr, 0, 0);
      if (fill > 0) {
        ctx.globalAlpha = fill;
        ctx.fillStyle = line;
        ctx.fillRect(x0 - 2, y0 - 2, x1 - x0 + 4, y1 - y0 + 4);
        ctx.globalAlpha = 1;
      }
      ctx.strokeStyle = line;
      ctx.lineWidth = width;
      ctx.setLineDash(dash);
      ctx.strokeRect(x0 - 2 + 0.5, y0 - 2 + 0.5, x1 - x0 + 4, y1 - y0 + 4);
      ctx.setLineDash([]);
    };
    const d = this.drag;
    if (this.picked && !(d && d.moved)) {
      const { page, hit } = this.picked;
      paint(page, (cam) => box(cam, hit.rect, [0, 0], 0.16, col.sel, 1.5));
    }
    if (this.hover && this.hoverPage >= 0 && !d && this.hover.master !== this.picked?.hit.master) {
      const h = this.hover;
      paint(this.hoverPage, (cam) => box(cam, h.rect, [0, 0], 0.1, col.hover, 1));
    }
    if (d && d.moved) {
      const t = this.target;
      paint(d.page, (cam) => {
        // das gezogene Gerät: halbtransparentes Feld an der Zeigerstelle
        box(cam, d.rect, [d.cur[0] - d.start[0], d.cur[1] - d.start[1]], 0.2, col.sel, 1.2, [4, 3]);
        ctx.setTransform(cam.dpr, 0, 0, cam.dpr, 0, 0);
        if (t) {
          const [x0, y0, x1, y1] = t.rail_rect;
          box(cam, [x0, y0, x1, y1], [0, 0], 0, col.sel, 1.5);
          // Einfügemarke zwischen den Geräten
          const sx = cam.ox + t.x * cam.zoom;
          ctx.strokeStyle = col.sel;
          ctx.lineWidth = 3;
          ctx.beginPath();
          ctx.moveTo(sx, cam.oy + (cam.paperH - (y1 + 6)) * cam.zoom);
          ctx.lineTo(sx, cam.oy + (cam.paperH - (y0 - 6)) * cam.zoom);
          ctx.stroke();
        } else {
          ctx.fillStyle = col.danger;
          ctx.font = "12px sans-serif";
          ctx.fillText("nicht ablegbar", cam.ox + d.cur[0] * cam.zoom + 12, cam.oy + (cam.paperH - d.cur[1]) * cam.zoom + 16);
        }
      });
    }
  }
}
