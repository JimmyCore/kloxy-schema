// Blattansicht: alle Blätter untereinander (fliessend), Kamera nur hier (kein Rundlauf zum Kern),
// Bild-Zwischenspeicher je Blatt und Stand, darüber eine Overlay-Ebene für Hover, Auswahl und Ziehen.
// Die Klasse hält Zustand und Kamera; Zeichnen, Eingabe, Simulation und Zwischenspeicher stehen in den Nachbardateien
// (overlay.ts, overlayLayers.ts, pointer.ts, simLayer.ts, pageCache.ts). Andere Teile der Oberfläche importieren über `index.ts`.

import { core, type AiPointer, type DragOut, type InputEv, type InputOut, type LineMark, type PageInfo, type PlacePlan } from "../ipc";
import type { Goto } from "../ipc_edit";
import type { RevMark, RevMarks, SimView } from "../ipc_check";
import type { ContextMenu, Crosshair, GridStyle } from "../ipc_settings";
import { decodePage, prepareImages, type Item } from "./decode";
import { AgentPointers } from "./agentPointer";
import { CabinetDrag } from "./cabinetDrag";
import { CameraMotion } from "./camera";
import { Clock, DUR, EASE, FadeSet, reducedMotion, SHARP_MS } from "./motion";
import { PerfMeter } from "./perf";
import { ghostKey, loadPlaceGhost, withTag } from "./placeGhost";
import { SNAP_LABEL, type SnapKind } from "./snapKind";
import { drawOverlay as paintOverlay } from "./overlay";
import { PageCache } from "./pageCache";
import { applyInput, attachPointer, clickAt, repeatPointer } from "./pointer";
import { renderPage, type Look } from "./render";
import { LEITWARTE, lookOf, resolveSheetTheme, type SheetPalette, type SheetTheme } from "./sheetTheme";
import { SimLayer } from "./simLayer";
import { readUiFont } from "./theme";
import { GAP, LABEL_H, MARGIN, pushCapped, type Anchor, type Loaded, type Metrics, type Slot } from "./types";

/** Antwortet der Kern so lange nicht auf eine Bewegung, kommt der Windows-Zeiger zurück (ms) */
const STALE_MS = 250;

export { cloudPath } from "./cloud";
export type { Metrics, Slot } from "./types";

export class SheetController {
  base: HTMLCanvasElement;
  over: HTMLCanvasElement;
  bctx: CanvasRenderingContext2D;
  octx: CanvasRenderingContext2D;
  pages: Loaded[] = [];
  zoom = 0.43;
  scrollX = 0;
  scrollY = 0;
  vw = 0;
  vh = 0;
  dpr = window.devicePixelRatio || 1;
  /** Bild-Zwischenspeicher je Blatt */
  cache = new PageCache();
  get cachePx() {
    return this.cache.px;
  }
  dirty = true;
  overDirty = true;
  /** höchstens so viele Blätter pro Bild neu rendern, damit Scrollen flüssig bleibt */
  rendersPerFrame = 1;
  /** fehlende Blätter selbst laden (im Messlauf aus, bis er die Blätter geholt hat) */
  autoLoad = true;
  hover = new Set<number>();
  /** Blenden von Hover und Auswahl (Fortschritt je Objekt); gezeichnet in overlay.ts */
  hoverFade = new FadeSet<number>(80);
  selFade = new FadeSet<number>(100);
  fadeHoverPage = -1;
  fadeSelPage = -1;
  /** Zeitgeber der Überblendungen im Overlay */
  fx = new Clock();
  /** Fang-Marke, wie sie gerade gezeichnet wird: immer am Fangpunkt `snapPt`, ohne Gleiten (nur zum Messen und Prüfen) */
  snapShown: { page: number; x: number; y: number } | null = null;
  /** Deckkraft der Beschriftungen am Zeiger (0 in schneller Bewegung) */
  labelA = 0;
  /** Zeiger: letzter Ort im Blatt, Geschwindigkeit (px/ms), Zeit der letzten Bewegung */
  ptr: { page: number; x: number; y: number } | null = null;
  ptrSpeed = 0;
  ptrT = 0;
  ptrPx: { x: number; y: number; t: number } | null = null;
  /** Zeiger steht über der Ansicht */
  inside = false;
  /** Zeit des letzten Radereignisses (Rasten kommen vereinzelt, ein Touchpad streamt dicht) */
  wheelT = 0;
  /** Verschieben mit der mittleren Taste läuft: Zeiger, letzter Ort, vorheriger Mauszeiger und die letzten Proben für das Auslaufen */
  pan: { id: number; x: number; y: number; cursor: string; s: { t: number; x: number; y: number }[] } | null = null;
  get panning() {
    return !!this.pan;
  }
  private settleTimer = 0;
  /** Kamera: Ziele und Schritt je Bild (camera.ts) */
  cam = new CameraMotion();
  /** Entwickler-Anzeige (Strg+Umschalt+F9) */
  perf = new PerfMeter();
  /** Zeit der letzten Zoom-Änderung durch eine Geste; solange sie kurz her ist, bleibt das gestreckte Bild stehen */
  zoomT = 0;
  private sharpTimer = 0;
  selection = new Set<number>();
  selPage = -1;
  drag: DragOut | null = null;
  dragPage = -1;
  hiddenKey = "";
  metrics: Metrics = { rtt: [], coreUs: [], overlayMs: [], renderMs: [], frameMs: [] };
  onChange: () => void = () => {};
  /** aktuelles Blatt (Mitte der Ansicht) hat gewechselt */
  onPage: (num: number) => void = () => {};
  onPointer: (p: { page: number; x: number; y: number } | null) => void = () => {};
  private ptrOut: { page: number; x: number; y: number } | null = null;
  private ptrQueued = false;
  /** Zeigerort an die Oberfläche melden, höchstens einmal je Bild (die Statusleiste muss nicht jede Bewegung neu zeichnen). */
  reportPointer(p: { page: number; x: number; y: number } | null) {
    this.ptr = p;
    this.ptrOut = p;
    this.ptrQueued = true;
    this.kick();
  }
  onSelection: (count: number, page: number) => void = () => {};
  /** Meldung und Zustand aus dem Kern nach einer Eingabe */
  onKernel: (message: string, flags: InputOut["flags"]) => void = () => {};
  /** das Schema hat sich durch eine Zeigeraktion geändert */
  onCommitted: () => void = () => {};
  /** diese Ansicht hat geänderte Blätter selbst neu geladen (Zeigeraktion, Schaltschrank): die anderen Tabs auch */
  onRefreshed: (changed: number[], gen: number) => void = () => {};
  /** Blatt-Tab: zeigt jetzt dieses Blatt (Sprung, Bild ab) */
  onOnly: (num: number) => void = () => {};
  /** alle Blätter des Projekts; ein Blatt-Tab zeigt davon nur `only` (docs/tabs-plan.md) */
  catalog: PageInfo[] = [];
  only: number | null = null;
  onAskText: () => void = () => {};
  /** Klick auf ein Feld des Schriftfelds: den Dialog öffnen (Befehl vom Kern) */
  onOpenCommand: (id: string) => void = () => {};
  /** Klick auf ein änderbares Feld des Schriftfelds: Eingabefeld darüber öffnen */
  onEditField: (f: NonNullable<InputOut["edit_field"]>, page: number) => void = () => {};
  /** Feld des Schriftfelds unter dem Zeiger */
  formField: InputOut["field"] = null;
  onEditText: (idx: number, text: string) => void = () => {};
  /** Doppelklick oder Strg+Klick auf einen Verweis: der Kern bittet um einen Sprung */
  onGoto: (g: Goto) => void = () => {};
  /** Rahmen, der nach einem Sprung kurz aufleuchtet (Blatt, Rahmen, Startzeit) */
  flash: { page: number; rect: [number, number, number, number]; t0: number; born: number } | null = null;
  /** markierte Anschlüsse der Mehrfachleitung */
  marks: [number, number][] = [];
  tracks: [number, number, number, number][] = [];
  /** Hilfslinien des Kerns beim Setzen und Verschieben von Geräten */
  guides: [number, number, number, number][] = [];
  /** Raster zeigen (F7) */
  showGrid = false;
  // ---------- Darstellung nach den Einstellungen ----------
  /** Form des Rasters: Punkte, Kreuze oder Linien */
  gridStyle: GridStyle = "punkte";
  /** Rasterweite der Einstellungen in Punkten; 0 = die des Blatts */
  gridStep = 0;
  /** Spalten des Formulars als Hilfslinien */
  showPaths = false;
  /** Mausrad geht blattweise (Einstellung „Seite“) statt fliessend */
  pageScroll = false;
  pageWheel = { acc: 0, t: 0 };
  pinsAlways = false;
  setLook(l: { gridStyle: GridStyle; crosshair?: Crosshair; localGrid?: boolean; gridStep: number; paths: boolean; pageScroll: boolean; pins?: boolean }) {
    const pins = !!l.pins;
    if (pins !== this.pinsAlways) {
      this.pinsAlways = pins;
      for (const q of this.pages) if (q.data) void this.load(q.info.num, true);
    }
    this.gridStyle = l.gridStyle;
    this.crosshair = l.crosshair ?? this.crosshair;
    this.localGrid = l.localGrid ?? this.localGrid;
    this.gridStep = l.gridStep;
    this.showPaths = l.paths;
    this.pageScroll = l.pageScroll;
    this.dirty = true;
    this.overDirty = true;
    this.kick();
  }
  /** Rechtsklick im Auswahl-Werkzeug: der Kern hat gewählt und liefert das Menü; die Oberfläche zeigt es am Zeiger. */
  onContext: (menu: ContextMenu, at: { x: number; y: number }) => void = () => {};
  /** Maus-Seitentasten: Zurück (true) und Vor (false) im Verlauf */
  onNavButton: (back: boolean) => void = () => {};
  setShowGrid(on: boolean) {
    if (on === this.showGrid) return;
    this.showGrid = on;
    this.overDirty = true;
    this.kick();
  }
  // ---------- Schema einschalten, Revisionsmarken, Bereich ----------
  /** Schema eingeschaltet (Färbung der Blätter, Klicks bedienen Geräte); der Zustand liegt in `SimLayer` */
  sim = new SimLayer();
  /** Klick bei eingeschaltetem Schema: Blatt, Blattpunkt, Toleranz, Alt (Kontakt erzwingen) */
  onSimClick: (page: number, x: number, y: number, tol: number, force: boolean) => void = () => {};
  /** Änderungen der Revision als Farbmarken (nach Blatt) */
  revMarks = new Map<number, RevMark[]>();
  /** Bereich, den „Bereich prüfen“ betrachtet */
  areaBox: { page: number; rect: [number, number, number, number] } | null = null;

  /** Färbung der Blätter setzen (`null` oder ausgeschaltet: keine). */
  setSim(v: SimView | null) {
    this.sim.set(v);
    this.overDirty = true;
    this.kick();
  }

  setRevMarks(m: RevMarks | null) {
    this.revMarks.clear();
    for (const k of m?.marks ?? []) {
      if (k.page <= 0 || !(k.new_box ?? k.old_box)) continue;
      const l = this.revMarks.get(k.page) ?? [];
      l.push(k);
      this.revMarks.set(k.page, l);
    }
    this.overDirty = true;
    this.kick();
  }

  setAreaBox(a: { page: number; rect: [number, number, number, number] } | null) {
    this.areaBox = a;
    this.overDirty = true;
    this.kick();
  }

  /** Autoconnect: vorgeschlagene Leitungen auf `autoPage` (Enter zieht sie). */
  autoLinks: [number, number, number, number][] = [];
  autoPage = -1;
  /** Griffe der gewählten Leitungen */
  handles: [[number, number], number][] = [];
  /** Anhaltspunkte der gewählten Geräte (Anschlüsse, Rahmenecken) und der Griff unter dem Zeiger, vom Kern */
  grips: [[number, number], number][] = [];
  gripHover: [number, number] | null = null;
  /** Reihe: Schritt und Anzahl der Kopien */
  arrayPlan: [[number, number], number] | null = null;
  /** Hinweis neben dem Fangpunkt: Länge und Winkel der Leitung */
  hint = "";
  /** die Vorschau reicht über die Seite hinaus (vom Kern): rot, Sperrzeiger, ein Klick würde abgelehnt */
  offSheet = false;
  /** Marken der Leitungsvorschau (Anfang, Verbindungspunkt, Ende am Anschluss, Kreuzung) auf `overlayPage` */
  lineMarks: LineMark[] = [];
  /** Hover im Auswahl-Werkzeug: Enden der Leitung und Anschlüsse des Geräts (offen oder belegt) und eine Zeile Auskunft */
  hoverMarks: LineMark[] = [];
  hoverText = "";
  /** aktuelles Werkzeug (für den Zeiger) */
  tool = "select";
  rubber: InputOut["rubber"] = null;
  preview: [number, number, number, number][] = [];
  snapPt: [number, number] | null = null;
  /** Art des Fangpunkts, vom Kern gemeldet */
  snapKind: SnapKind | null = null;
  /** Zeiger steht über diesem Blatt (-1: über keinem) */
  overPage = -1;
  // ---------- Fadenkreuz ----------
  /** Fadenkreuz in den Zeichenwerkzeugen: klein, ganz oder aus (Einstellung) */
  crosshair: Crosshair = "klein";
  /** Fleck aus Rasterpunkten am Fadenkreuz, solange das Raster aus ist (Einstellung) */
  localGrid = true;
  /** Erworbene Spurpunkte (vom Kern, auf `overlayPage`): kleine Kreuze im Bild */
  acquired: [number, number][] = [];
  /** Alt gehalten: der Kern fängt nicht, der Zeiger ist frei */
  altDown = false;
  altAttached = false;
  /** Timer für „Zeiger ruht“ (meldet nach etwa 300 ms einen Spurpunkt zum Erwerben) */
  dwellTimer = 0;
  /** Zeiger, den das Werkzeug sonst zeigt (Pfeil oder Kreuz); das Fadenkreuz ersetzt ihn über dem Blatt */
  private baseCursor = "default";
  /** Zähler der gesendeten Bewegungen und der letzten beantworteten; Zeit, seit der die älteste Bewegung ohne Antwort ist */
  moveSeq = 0;
  answeredSeq = 0;
  pendingSince = 0;
  private seqs = new WeakMap<InputEv, number>();
  private staleTimer = 0;
  overlayPage = -1;
  /** Schattenbild des Symbols, das gesetzt wird (um den Einfügepunkt) */
  ghost: Item[] | null = null;
  /** Symbol-Werkzeug: der Plan des Klicks (Einbinden, Anschlüsse, Kennzeichen) und das Schattenbild mit dem Kennzeichen der Vorschau */
  placePlan: PlacePlan | null = null;
  /** Feldabgang: was ein Klick setzte (Gerät, Klemmen), vom Kern */
  feederPlan: InputOut["feeder"] = null;
  private ghostFor = "";
  private ghostId = "";
  private ghostTagged: { src: Item[]; tag: string; items: Item[] } | null = null;
  /** letzter Zeigerort im Fenster (Position des Symbol-Wählers) */
  lastClient: { x: number; y: number } | null = null;
  /** Vorlage des Blatts (Beschreibung) und ihre fertig aufgelösten Farben für das Zeichnen */
  sheetDef: SheetTheme = LEITWARTE;
  private themeOpts: { major: boolean; every: number | null; glow: boolean | null } = { major: true, every: null, glow: null };
  theme: SheetPalette = resolveSheetTheme(LEITWARTE, { ...this.themeOpts, font: readUiFont() });
  look: Look = lookOf(LEITWARTE);
  private shownPage = -1;
  private raf = 0;
  private queue: InputEv[] = [];
  private inflight = false;
  private lastFrame = 0;
  private stamps = new WeakMap<InputEv, number>();
  /** Zeitstempel des Zeigerereignisses, dessen Antwort als Nächstes im Overlay erscheint */
  pendingStamp = 0;
  private lay: { z: number; sx: number; vw: number; infos: PageInfo[]; slots: Slot[] } | null = null;

  constructor(base: HTMLCanvasElement, over: HTMLCanvasElement) {
    this.base = base;
    this.over = over;
    this.bctx = base.getContext("2d", { alpha: false })!;
    this.octx = over.getContext("2d")!;
    attachPointer(this);
  }

  /**
   * Vorlage des Blatts setzen (Farben, Raster, Hilfslinien, Auswahl …); zeichnet sofort neu. Ändert sich nur das Hauptraster
   * oder der Schein, bleiben die Bilder der Blätter im Zwischenspeicher: sie zeigen nur das Blatt, Raster und Schein liegen im Overlay.
   */
  setSheetTheme(def: SheetTheme, o: { major?: boolean; every?: number | null; glow?: boolean | null } = {}) {
    const next = { major: o.major ?? true, every: o.every ?? null, glow: o.glow ?? null };
    const same = def.id === this.sheetDef.id;
    if (same && next.major === this.themeOpts.major && next.every === this.themeOpts.every && next.glow === this.themeOpts.glow) return;
    this.themeOpts = next;
    this.sheetDef = def;
    this.theme = resolveSheetTheme(def, { ...next, font: readUiFont() });
    this.look = lookOf(def);
    if (!same) this.clearCache();
    this.dirty = true;
    this.overDirty = true;
    this.kick();
  }

  /** Blatt in der Mitte der Ansicht */
  currentPage(): number {
    const mid = this.scrollY + this.vh / 2;
    let best = this.pages[0]?.info.num ?? 0;
    for (const s of this.layout()) {
      if (s.top - LABEL_H <= mid) best = s.num;
    }
    return best;
  }

  /** Zum Blatt springen: als kurze Kamerafahrt, mit `smooth = false` sofort. Ein Blatt-Tab wechselt dafür sein Blatt. */
  scrollToPage(num: number, smooth = true) {
    if (this.only !== null && num !== this.only && this.catalog.some((p) => p.num === num)) {
      this.showOnly(num);
      smooth = false;
    }
    const s = this.layout().find((q) => q.num === num);
    if (!s) return;
    const y = s.top - LABEL_H - 8;
    if (smooth) this.flyTo(this.scrollX, y);
    else this.scrollTo(y);
    this.onChange();
  }

  /** Ansicht so verschieben, dass der Blattpunkt `at` in der Mitte liegt (Kamerafahrt); `rect` leuchtet kurz auf. */
  focusOn(page: number, at: [number, number], rect: [number, number, number, number] | null) {
    const s = this.layout().find((q) => q.num === page);
    const p = this.pages.find((q) => q.info.num === page);
    if (!s || !p) return;
    const y = s.top + (p.info.paper[3] - at[1]) * this.zoom - this.vh / 2;
    // waagerecht nur, wenn der Inhalt breiter ist als die Ansicht
    const x = this.contentWidth() > this.vw ? s.left + this.scrollX + at[0] * this.zoom - this.vw / 2 : this.scrollX;
    this.flyTo(x, y);
    this.flash = rect ? { page, rect, t0: -1, born: performance.now() } : null;
    this.onChange();
    this.overDirty = true;
    this.kick();
  }

  stepPage(delta: number) {
    const nums = this.catalog.map((p) => p.num);
    const i = nums.indexOf(this.currentPage());
    const next = nums[Math.min(nums.length - 1, Math.max(0, i + delta))];
    if (next !== undefined) this.scrollToPage(next);
  }

  /** Alle Blätter des Projekts; ein Blatt-Tab nimmt davon nur sein Blatt. */
  setPages(pages: PageInfo[]) {
    this.cam.cancel();
    this.catalog = pages;
    const shown = this.only === null ? pages : pages.filter((p) => p.num === this.only);
    this.pages = shown.map((info) => ({ info, data: null, locks: [], pins: [], tok: 0, loading: false, fetchMs: 0, decodeMs: 0 }));
    this.clampScroll();
    this.dirty = true;
    this.kick();
  }

  /** Nur dieses Blatt zeigen (Blatt-Tab), ganz eingepasst; `null`: alle Blätter. */
  showOnly(num: number | null) {
    const changed = num !== this.only;
    this.only = num;
    this.setPages(this.catalog);
    if (num !== null) this.fitPage();
    if (changed && num !== null) this.onOnly(num);
  }

  /** Das ganze Blatt in die Ansicht (Blatt-Tab); ohne Grösse (verborgener Tab) erst beim nächsten `resize`. */
  fitPage() {
    const p = this.pages[0]?.info.paper;
    if (!p || this.vw <= 0 || this.vh <= 0) {
      this.fitPending = true;
      return;
    }
    this.fitPending = false;
    this.setZoom(Math.min((this.vw - 2 * MARGIN) / p[2], (this.vh - 2 * MARGIN - LABEL_H) / p[3]));
    this.scrollTo(0);
  }
  private fitPending = false;

  resize(w: number, h: number) {
    // verborgener Tab: Grösse 0 nicht übernehmen, sonst stimmen Zoom und Bilder danach nicht
    if (w <= 0 || h <= 0) return;
    this.dpr = window.devicePixelRatio || 1;
    this.vw = w;
    this.vh = h;
    for (const c of [this.base, this.over]) {
      c.width = Math.round(w * this.dpr);
      c.height = Math.round(h * this.dpr);
      c.style.width = w + "px";
      c.style.height = h + "px";
    }
    this.clampScroll();
    this.dirty = true;
    this.overDirty = true;
    this.kick();
    if (this.fitPending) this.fitPage();
  }

  // ---------- Aufteilung ----------

  /** Breite des Inhalts: das breiteste Blatt mit Rand, mindestens die Ansicht */
  contentWidth(z = this.zoom): number {
    let w = 0;
    for (const p of this.pages) w = Math.max(w, p.info.paper[2]);
    return Math.max(this.vw, w * z + 2 * MARGIN);
  }

  /**
   * Lage der Blätter bei Zoom `z` und waagerechter Verschiebung `sx` (Standard: der gezeichnete Stand). Blätter stehen untereinander,
   * schmalere mittig zum breitesten. Das Ergebnis des gezeichneten Stands wird zwischengemerkt, solange sich nichts ändert.
   */
  layout(z = this.zoom, sx = this.scrollX): Slot[] {
    const live = z === this.zoom && sx === this.scrollX;
    const lay = this.lay;
    if (live && lay && lay.z === z && lay.sx === sx && lay.vw === this.vw && lay.infos.length === this.pages.length && lay.infos.every((i, k) => i === this.pages[k].info)) return lay.slots;
    const out: Slot[] = [];
    const cw = this.contentWidth(z);
    let y = MARGIN;
    for (const p of this.pages) {
      const [, , pw, ph] = p.info.paper;
      const w = pw * z;
      const h = ph * z;
      out.push({ num: p.info.num, top: y + LABEL_H, left: (cw - w) / 2 - sx, w, h });
      y += LABEL_H + h + GAP;
    }
    if (live) this.lay = { z, sx, vw: this.vw, infos: this.pages.map((p) => p.info), slots: out };
    return out;
  }

  contentHeight(z = this.zoom): number {
    if (!this.pages.length) return 0;
    let h = 2 * MARGIN + (this.pages.length - 1) * GAP;
    for (const p of this.pages) h += LABEL_H + p.info.paper[3] * z;
    return h;
  }

  /** Blattbreite einpassen: sofort, mit `smooth` als Kamerafahrt um die Mitte der Ansicht. */
  fitWidth(smooth = false) {
    const maxW = Math.max(...this.pages.map((p) => p.info.paper[2]), 1);
    const z = (this.vw - 2 * MARGIN) / maxW;
    if (smooth) this.zoomFly(z);
    else this.setZoom(z);
  }

  clampZoom(z: number) {
    return Math.min(8, Math.max(0.1, z));
  }

  /** Bezugspunkt für einen Zoom an der Bildschirmstelle: das Blatt darunter (sonst das nächstgelegene). */
  anchorAt(ax: number, ay: number): Anchor | null {
    const hit = this.pageAt(ax, ay);
    if (hit) return { num: hit.num, px: hit.x, py: hit.y, ax, ay };
    let best: Slot | null = null;
    let bd = Infinity;
    for (const s of this.layout()) {
      const top = s.top - this.scrollY;
      const d = ay < top ? top - ay : ay > top + s.h ? ay - top - s.h : 0;
      if (d < bd) {
        bd = d;
        best = s;
      }
    }
    const p = best && this.pages.find((q) => q.info.num === best!.num);
    if (!best || !p) return null;
    return { num: best.num, px: (ax - best.left) / this.zoom, py: p.info.paper[3] - (ay - (best.top - this.scrollY)) / this.zoom, ax, ay };
  }

  /** Zoom `z` setzen und die Ansicht so legen, dass der Blattpunkt des Bezugs an seiner Bildschirmstelle bleibt. */
  private placeAt(z: number, a: Anchor) {
    const slot = this.layout(z, 0).find((q) => q.num === a.num);
    const p = this.pages.find((q) => q.info.num === a.num);
    this.zoom = z;
    if (slot && p) {
      this.scrollX = slot.left + a.px * z - a.ax;
      this.scrollY = slot.top + (p.info.paper[3] - a.py) * z - a.ay;
    }
  }

  /** Ein Schritt eines laufenden Zooms (aus camera.ts): Bezugspunkt bleibt fest, das Blatt wird gestreckt statt neu gerastert. */
  zoomLive(z: number, a: Anchor, gesture: boolean) {
    this.placeAt(this.clampZoom(z), a);
    this.clampScroll();
    if (gesture) this.markZoomGesture();
    this.dirty = true;
    this.overDirty = true;
  }

  /** Das gestreckte Bild bleibt stehen, bis der Zoom kurz ruht; dann wird scharf neu gerastert. */
  private markZoomGesture() {
    this.zoomT = performance.now();
    window.clearTimeout(this.sharpTimer);
    this.sharpTimer = window.setTimeout(() => {
      this.sharpTimer = 0;
      this.dirty = true;
      this.kick();
    }, SHARP_MS + 12);
  }

  /** Zoom sofort setzen (Prüfstand, Programmstart); der Punkt unter `anchor` (Standard: Mitte) bleibt fest. */
  setZoom(z: number, anchor?: { x: number; y: number }) {
    this.cam.cancel();
    z = this.clampZoom(z);
    const a = this.anchorAt(anchor?.x ?? this.vw / 2, anchor?.y ?? this.vh / 2);
    if (a) this.placeAt(z, a);
    else this.zoom = z;
    this.clampScroll();
    this.dirty = true;
    this.overDirty = true;
    this.kick();
    this.onChange();
  }

  /** Rad-Zoom: Ziel = jetziges Ziel mal `factor`, das Bild nähert sich in rund 140 ms; mehrere Rasten summieren sich. */
  zoomBy(factor: number, anchor?: { x: number; y: number }) {
    const ax = anchor?.x ?? this.vw / 2;
    const ay = anchor?.y ?? this.vh / 2;
    const base = this.cam.zoomGoal?.z ?? this.zoom;
    const z = this.clampZoom(base * factor);
    if (reducedMotion()) return this.setZoom(z, { x: ax, y: ay });
    const prev = this.cam.zoomGoal?.a;
    const a = prev && Math.abs(prev.ax - ax) < 3 && Math.abs(prev.ay - ay) < 3 ? prev : this.anchorAt(ax, ay);
    if (!a) return;
    this.cam.takeOver();
    this.cam.zoomGoal = { z, a };
    this.kick();
  }

  /** Touchpad-Zwicken und feine Rad-Schritte: direkt, ohne Annäherung (die Geste ist schon fein). */
  pinchZoom(factor: number, anchor: { x: number; y: number }) {
    this.cam.takeOver();
    const a = this.anchorAt(anchor.x, anchor.y);
    if (!a) return;
    this.zoomLive(this.zoom * factor, a, true);
    this.onChange();
    this.settleSoon();
    this.kick();
  }

  /** Nach direkten Gesten (Touchpad) kurz warten, dann den Zeiger neu melden. */
  private settleSoon() {
    window.clearTimeout(this.settleTimer);
    this.settleTimer = window.setTimeout(() => {
      this.settleTimer = 0;
      if (!this.cam.busy) this.camSettled();
    }, 140);
  }

  /** Kamerafahrt zu Zoom `z` um die Mitte der Ansicht (Ganzes Blatt). */
  zoomFly(z: number) {
    z = this.clampZoom(z);
    const far = Math.abs(Math.log(z / this.zoom));
    const a = this.anchorAt(this.vw / 2, this.vh / 2);
    if (!a || reducedMotion() || far < 0.002) return this.setZoom(z);
    this.cam.takeOver();
    this.cam.zoomAnim = { z0: this.zoom, z1: z, a, t0: performance.now(), dur: Math.min(DUR.slow + 140, DUR.slow + far * 90), ease: EASE.inOut };
    this.kick();
  }

  /** Kamerafahrt zu einer Verschiebung (Blatt springen, Fokus); die Dauer wächst mit der Strecke. */
  flyTo(x: number, y: number) {
    const H = Math.max(0, this.contentHeight() - this.vh);
    const W = Math.max(0, this.contentWidth() - this.vw);
    x = Math.max(0, Math.min(x, W));
    y = Math.max(0, Math.min(y, H));
    const dist = Math.hypot(x - this.scrollX, y - this.scrollY);
    if (dist < 1) return;
    if (reducedMotion() || dist < 3) return this.scrollTo(y, x);
    this.cam.takeOver();
    this.cam.scrollAnim = { x0: this.scrollX, y0: this.scrollY, x1: x, y1: y, t0: performance.now(), dur: Math.min(420, 170 + dist * 0.09) };
    // das Ziel gleich laden, damit es bei der Ankunft nicht weiss ist (die Blätter dazwischen laden erst nach der Fahrt)
    if (this.autoLoad) for (const s of this.layout()) if (s.top + s.h > y && s.top - LABEL_H < y + this.vh) void this.load(s.num);
    this.kick();
  }

  /** Verschieben um `dx`, `dy` (Rad): Rasten gleiten zum Ziel, feine Werte (Touchpad) wirken sofort. */
  scrollBy(dx: number, dy: number, smooth: boolean) {
    this.cam.takeOver(true);
    if (!smooth || reducedMotion()) {
      this.cam.glide = null;
      this.scrollX += dx;
      this.scrollY += dy;
      this.clampScroll();
      this.dirty = true;
      this.overDirty = true;
      this.settleSoon();
      this.kick();
      return;
    }
    const W = Math.max(0, this.contentWidth() - this.vw);
    const H = Math.max(0, this.contentHeight() - this.vh);
    const g = this.cam.glide ?? { x: this.scrollX, y: this.scrollY };
    this.cam.glide = { x: Math.max(0, Math.min(g.x + dx, W)), y: Math.max(0, Math.min(g.y + dy, H)) };
    this.kick();
  }

  /** Grösste Verschiebung (rechts, unten) bei der jetzigen Grösse von Inhalt und Ansicht. */
  maxScroll() {
    return { x: Math.max(0, this.contentWidth() - this.vw), y: Math.max(0, this.contentHeight() - this.vh) };
  }

  clampScroll() {
    const m = this.maxScroll();
    this.scrollX = Math.max(0, Math.min(this.scrollX, m.x));
    this.scrollY = Math.max(0, Math.min(this.scrollY, m.y));
  }

  /** Sofort verschieben (Programmstart, Prüfstand); beendet laufende Fahrten. */
  scrollTo(y: number, x = this.scrollX) {
    this.cam.cancel();
    this.scrollX = x;
    this.scrollY = y;
    this.clampScroll();
    this.dirty = true;
    this.overDirty = true;
    this.kick();
  }

  /** Entwickler-Anzeige ein- und ausschalten (Strg+Umschalt+F9). */
  togglePerf() {
    this.perf.reset();
    this.perf.toggle(this.over.parentElement!, () => `Zoom ${this.zoom.toFixed(2)}  Bilder ${Math.round((this.cachePx * 4) / 1048576)} MB  Pixel ${this.base.width}x${this.base.height}`);
  }

  /** Klick von aussen an einer Fensterstelle (Symbol aus dem Wähler aufs Blatt gezogen); `true`, wenn dort ein Blatt liegt. */
  clickAtClient(x: number, y: number, alt = false): boolean {
    return clickAt(this, x, y, alt);
  }

  /** Die Zeigerstelle noch einmal melden (nach Drehen des Symbols: der Plan und das Schattenbild stimmen dann gleich). */
  resendPointer() {
    repeatPointer(this);
  }

  /** Die Kamera ist zur Ruhe gekommen: das Objekt unter dem stehenden Zeiger neu bestimmen (Hover stimmt nach dem Zoomen wieder). */
  camSettled() {
    this.dirty = true;
    repeatPointer(this);
  }

  /** Blatt und Blattpunkt unter einer Bildschirmstelle */
  pageAt(x: number, y: number): { num: number; x: number; y: number; paperH: number } | null {
    for (const s of this.layout()) {
      const top = s.top - this.scrollY;
      if (y >= top - 4 && y <= top + s.h + 4 && x >= s.left - 4 && x <= s.left + s.w + 4) {
        const p = this.pages.find((q) => q.info.num === s.num)!;
        const ph = p.info.paper[3];
        return { num: s.num, x: (x - s.left) / this.zoom, y: ph - (y - top) / this.zoom, paperH: ph };
      }
    }
    return null;
  }

  // ---------- Laden ----------

  async load(num: number, force = false): Promise<Loaded | undefined> {
    const p = this.pages.find((q) => q.info.num === num);
    if (!p || (p.loading && !force) || (p.data && !force)) return p;
    p.loading = true;
    const tok = ++p.tok;
    try {
      const t0 = performance.now();
      const buf = await core.page(num);
      const t1 = performance.now();
      const data = decodePage(buf);
      const locks = await core.lockedFrames(num).catch(() => []);
      const pins = this.pinsAlways ? await core.pinOverlay(num).catch(() => []) : [];
      await prepareImages(data);
      // ein neuerer Auftrag (oder „refresh“) hat uns überholt: Ergebnis verwerfen
      if (tok !== p.tok) return p;
      p.decodeMs = performance.now() - t1;
      p.fetchMs = t1 - t0;
      p.data = data;
      p.locks = locks;
      p.pins = pins;
      // ein Bild, das während des Ladens mit dem neuen Stand, aber den alten Daten entstand, ist veraltet
      if (force) this.cache.drop(num);
      this.dirty = true;
      this.overDirty = true;
      this.kick();
      return p;
    } finally {
      if (tok === p.tok) p.loading = false;
    }
  }

  // ---------- Zwischenspeicher ----------

  clearCache() {
    this.cache.clear();
    this.dirty = true;
  }

  // ---------- Zeichnen ----------

  kick() {
    if (!this.raf) this.raf = requestAnimationFrame((t) => this.frame(t));
  }

  frame(t: number) {
    this.raf = 0;
    const w0 = performance.now();
    if (this.lastFrame) {
      pushCapped(this.metrics.frameMs, t - this.lastFrame);
      this.perf.interval.push(t - this.lastFrame);
    }
    this.lastFrame = t;
    const moving = this.cam.step(this, t);
    if (this.ptrQueued) {
      this.ptrQueued = false;
      this.onPointer(this.ptrOut);
    }
    let again = false;
    if (this.dirty) again = this.drawBase() || again;
    if (this.overDirty) this.drawOverlay();
    const cur = this.currentPage();
    if (cur !== this.shownPage) {
      this.shownPage = cur;
      this.onPage(cur);
    }
    this.perf.frame.push(performance.now() - w0);
    if (again) {
      // noch nicht alle sichtbaren Blätter gezeichnet (ein Blatt pro Bild): im nächsten Bild weiter
      this.dirty = true;
      this.kick();
    } else if (moving) this.kick();
    if (!again && !moving) this.lastFrame = 0;
  }

  /** Das gestreckte Bild bleibt stehen: ein Zoom läuft oder ist erst kurz her. */
  private holdSharp(now: number): boolean {
    return this.cam.zoomBusy || now - this.zoomT < SHARP_MS;
  }

  /** Grundebene; liefert true, wenn noch Blätter fehlen. */
  drawBase(): boolean {
    this.dirty = false;
    const ctx = this.bctx;
    const hold = this.holdSharp(performance.now());
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = this.theme.bg;
    ctx.fillRect(0, 0, this.base.width, this.base.height);
    // neben dem Blatt gibt es keinen Platz: der Grund ist grau schraffiert (läuft mit dem Blatt mit, die Blätter decken ihn zu)
    const hatch = this.hatchPattern(ctx);
    if (hatch) {
      hatch.setTransform(new DOMMatrix().translateSelf(-this.scrollX * this.dpr, -this.scrollY * this.dpr));
      ctx.fillStyle = hatch;
      ctx.fillRect(0, 0, this.base.width, this.base.height);
    }
    let budget = this.rendersPerFrame;
    let missing = false;
    for (const s of this.layout()) {
      const top = s.top - this.scrollY;
      if (top + s.h < -LABEL_H || top - LABEL_H > this.vh) continue;
      const p = this.pages.find((q) => q.info.num === s.num)!;
      // Beschriftung
      ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
      ctx.fillStyle = this.theme.label;
      ctx.font = `600 13px ${this.theme.font}`;
      ctx.textBaseline = "alphabetic";
      ctx.fillText(`${s.num}  ${p.info.title}`, s.left, top - 9);
      // Papierrand, damit das dunkle Blatt sich vom Grund abhebt
      ctx.strokeStyle = this.theme.line;
      ctx.lineWidth = 1;
      ctx.strokeRect(s.left - 0.5, top - 0.5, s.w + 1, s.h + 1);
      if (!p.data) {
        ctx.fillStyle = this.look.paper;
        ctx.fillRect(s.left, top, s.w, s.h);
        missing = true;
        this.perf.blank++;
        // während einer Kamerafahrt keine Blätter laden, an denen sie nur vorbeifährt
        if (this.autoLoad && !this.cam.flying) void this.load(s.num);
        continue;
      }
      const hidden = this.dragPage === s.num ? this.hiddenKey : "";
      const gen = p.info.gen;
      let c = this.cache.lookup(s.num, gen, hidden);
      const exact = !!c && Math.abs(c.zoom - this.zoom) < 1e-6;
      const have = c ?? this.cache.any(s.num);
      // beim Zoomen das vorhandene Bild strecken; scharf neu rastern erst nach Ruhe (nur wenn es überhaupt ein Bild gibt)
      if (!exact && budget > 0 && !(hold && have)) {
        budget--;
        const hid = hidden ? new Set(this.drag?.hidden ?? []) : undefined;
        const r = renderPage(p.data, this.zoom, this.dpr, hid, this.look);
        pushCapped(this.metrics.renderMs, r.ms);
        this.perf.rendered++;
        this.cache.store(s.num, `${gen}|${this.zoom}|${hidden}`, r.canvas, this.zoom);
        c = this.cache.any(s.num);
      } else if (!exact && !hold) missing = true;
      const sharp = !!c && Math.abs(c.zoom - this.zoom) < 1e-6;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      if (c && sharp) {
        this.perf.hit++;
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(c.canvas, Math.round(s.left * this.dpr), Math.round(top * this.dpr), Math.round(s.w * this.dpr), Math.round(s.h * this.dpr));
      } else {
        // gestreckt (Zoom läuft, Stand noch nicht gerendert): vorhandenes Bild ohne Runden der Kanten, sonst zittern sie; ohne Bild weiss
        const any = c ?? this.cache.any(s.num);
        if (any) {
          this.perf.scaled++;
          ctx.imageSmoothingEnabled = true;
          ctx.drawImage(any.canvas, s.left * this.dpr, top * this.dpr, s.w * this.dpr, s.h * this.dpr);
        } else {
          this.perf.blank++;
          ctx.fillStyle = this.look.paper;
          ctx.fillRect(s.left * this.dpr, top * this.dpr, s.w * this.dpr, s.h * this.dpr);
        }
      }
    }
    return missing;
  }

  private hatch: { key: string; pat: CanvasPattern | null } | null = null;

  /** Schraffur des Grunds neben dem Blatt: feine Schräge alle 8 px, in der Farbe der Vorlage; je Vorlage und Pixeldichte einmal. */
  private hatchPattern(ctx: CanvasRenderingContext2D): CanvasPattern | null {
    const key = `${this.theme.hatch}|${this.dpr}`;
    if (this.hatch?.key === key) return this.hatch.pat;
    const n = Math.max(4, Math.round(8 * this.dpr));
    const tile = document.createElement("canvas");
    tile.width = tile.height = n;
    const t = tile.getContext("2d");
    let pat: CanvasPattern | null = null;
    if (t) {
      t.strokeStyle = this.theme.hatch;
      t.lineWidth = Math.max(1, this.dpr);
      t.beginPath();
      // von unten links nach oben rechts, über die Kacheln nahtlos (die Ecken mitgezeichnet)
      for (const o of [-n, 0, n]) {
        t.moveTo(o, n);
        t.lineTo(o + n, 0);
      }
      t.stroke();
      pat = ctx.createPattern(tile, "repeat");
    }
    this.hatch = { key, pat };
    return pat;
  }

  drawOverlay() {
    paintOverlay(this);
  }

  /** Geraete der Schaltschrank-Ansicht mit der Maus ziehen (siehe cabinetDrag.ts). */
  cabinet = new CabinetDrag({
    refresh: (c, g) => {
      this.refresh(c, g);
      this.onRefreshed(c, g);
    },
    applied: (r) => {
      this.onKernel(r.message, r.flags);
      this.onCommitted();
    },
    say: (m) => this.onKernel(m, null),
    redraw: () => {
      this.overDirty = true;
      this.kick();
    },
    colors: () => ({ sel: this.theme.sel, hover: this.theme.hover, danger: "#d63031", label: this.theme.label }),
    zoom: () => this.zoom,
    cursor: (c) => {
      this.over.style.cursor = c;
    },
  });

  /** Zeiger der Agenten (Orte ihrer Werkzeugaufrufe aus dem Zustandsbild der KI). */
  agentPtrs = new AgentPointers();

  setAgentPointers(list: AiPointer[]) {
    this.agentPtrs.update(list, performance.now());
    this.overDirty = true;
    this.kick();
  }

  hoverPage = -1;

  // ---------- Eingabe ----------

  /** Rahmen der Objekte `ids` auf Blatt `page` (das Neue eines Vorschlags der KI); `null`, wenn es keine gibt. */
  proposalBox(page: number, ids: number[]): [number, number, number, number] | null {
    const want = new Set(ids);
    const items = this.pages.find((q) => q.info.num === page)?.data?.items;
    if (!items) return null;
    let b: [number, number, number, number] | null = null;
    const add = (x0: number, y0: number, x1: number, y1: number) => {
      b = b ? [Math.min(b[0], x0), Math.min(b[1], y0), Math.max(b[2], x1), Math.max(b[3], y1)] : [x0, y0, x1, y1];
    };
    for (const it of items) {
      if (!want.has(it.obj)) continue;
      if (it.k === 0) {
        for (let i = 0; i + 1 < it.pts.length; i += 2) add(it.pts[i], it.pts[i + 1], it.pts[i], it.pts[i + 1]);
      } else if (it.k === 1) add(it.ox, it.oy, it.ox + it.w, it.oy + it.h);
      else add(it.rect[0], it.rect[1], it.rect[2], it.rect[3]);
    }
    return b;
  }

  /** Zum Vorschlag der KI springen: das Blatt laden, die Ansicht auf seine Objekte legen, den Bereich aufleuchten lassen. */
  async focusProposal(page: number, ids: number[]): Promise<boolean> {
    await this.load(page);
    const b = this.proposalBox(page, ids);
    if (!b) {
      this.scrollToPage(page);
      return false;
    }
    const pad = 12;
    this.focusOn(page, [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2], [b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad]);
    return true;
  }

  /** Blatt, auf dem das Ziehen begann (-1: keines) */
  downPage = -1;

  /** Vorschlag der KI: diese Objekte auf diesem Blatt hat sie neu gesetzt, sie werden grün gezeichnet (Neues des Nutzers daneben nicht). */
  proposal: { page: number; ids: Set<number> } | null = null;

  setProposal(p: { page: number; ids: Set<number> } | null) {
    this.proposal = p;
    this.overDirty = true;
    this.kick();
  }

  setGhost(items: Item[] | null) {
    this.ghost = items;
    if (!items) {
      this.ghostFor = "";
      this.ghostId = "";
    }
    this.overDirty = true;
    this.kick();
  }

  /** Symbol-Werkzeug: das Schattenbild in der Stellung des Plans bereithalten (nachladen, wenn gedreht oder gespiegelt wurde). */
  ensurePlaceGhost(p: PlacePlan) {
    const key = ghostKey(p.id, p.rot, p.mirror);
    if (key === this.ghostFor) return;
    // anderes Symbol: das Schattenbild des alten steht nicht einen Augenblick unter dem Plan des neuen (gedreht bleibt das alte Bild bis zum neuen)
    if (this.ghostId !== p.id) {
      this.ghost = null;
      this.ghostTagged = null;
    }
    this.ghostFor = key;
    this.ghostId = p.id;
    void loadPlaceGhost(p.id, p.rot, p.mirror).then((items) => {
      if (items && this.ghostFor === key) this.setGhost(items);
    });
  }

  /**
   * Das Schattenbild eines eben gewählten Symbols (ungedreht) vorab zeigen, solange der Plan des Kerns noch fehlt. Hat der Plan
   * das Symbol schon, in seiner Stellung (R gedrückt, bevor dieses Bild ankam), bleibt sein Bild.
   */
  seedGhost(id: string, items: Item[] | null) {
    if (this.ghostFor.startsWith(`${id}|`) || this.placePlan?.id === id) return;
    this.ghostId = id;
    this.setGhost(items);
  }

  /** Schattenbild des Symbol-Werkzeugs mit dem Kennzeichen der Vorschau (aus dem Zwischenspeicher, solange sich nichts ändert). */
  placeGhostItems(): Item[] | null {
    const g = this.ghost;
    const tag = this.placePlan?.tag ?? "";
    if (!g) return null;
    if (this.ghostTagged?.src !== g || this.ghostTagged.tag !== tag) this.ghostTagged = { src: g, tag, items: withTag(g, tag) };
    return this.ghostTagged.items;
  }

  /** Esc oder Rechtsklick: laufenden Vorgang abbrechen. */
  cancel() {
    this.cabinet.cancel();
    this.autoLinks = [];
    this.rubber = null;
    this.preview = [];
    this.lineMarks = [];
    this.drag = null;
    this.dragPage = -1;
    this.hiddenKey = "";
    this.downPage = -1;
    this.dirty = true;
    this.overDirty = true;
    void this.send({ kind: "cancel", page: this.overlayPage, x: 0, y: 0, tol: 1 });
    this.kick();
  }

  /** Reihe: getippte Ziffer. */
  digit(d: number) {
    void this.send({ kind: "digit", page: this.overlayPage, x: d, y: 0, tol: 1 });
  }

  /** Enter oder Rechtsklick bei Formen: Vieleck oder Kurve abschliessen. */
  finish() {
    void this.send({ kind: "finish", page: this.overlayPage, x: 0, y: 0, tol: 1 });
  }

  /** Tab: bei der Leitung zuerst die andere Richtung laufen. */
  flip() {
    void this.send({ kind: "flip", page: this.overlayPage, x: 0, y: 0, tol: 1 });
  }

  /** Neuer Stand in der Blattliste, auch für Blätter, die ein Blatt-Tab gerade nicht zeigt: wechselt er dorthin, gilt der
   *  neue Stand (der Stand ist Schlüssel der gerasterten Bilder, ein alter zeigte das alte Bild). */
  noteGen(changed: number[], gen: number) {
    if (changed.some((n) => this.catalog.some((p) => p.num === n && p.gen !== gen))) this.catalog = this.catalog.map((p) => (changed.includes(p.num) ? { ...p, gen } : p));
  }

  /** Blätter haben sich geändert (Befehl, Rückgängig): Zwischenspeicher verwerfen, sichtbare gleich neu laden. */
  refresh(changed: number[], gen: number) {
    this.noteGen(changed, gen);
    this.cabinet.invalidate(changed);
    this.autoLinks = [];
    const vis = new Set(this.layout().filter((s) => s.top - this.scrollY < this.vh && s.top + s.h - this.scrollY > 0).map((s) => s.num));
    for (const n of changed) {
      const p = this.pages.find((q) => q.info.num === n);
      if (!p) continue;
      p.info = { ...p.info, gen };
      if (vis.has(n)) void this.load(n, true);
      else {
        p.tok++;
        p.loading = false;
        p.data = null;
      }
    }
    this.hover.clear();
    this.dirty = true;
    this.overDirty = true;
    this.kick();
  }

  setSelection(ids: number[], page: number) {
    this.selection = new Set(ids);
    this.selPage = page;
    // Griffe und Anhaltspunkte gehören zum alten Stand (gelöscht, verschoben, gedreht): weg, und gleich neu vom Kern holen
    this.grips = [];
    this.handles = [];
    this.gripHover = null;
    repeatPointer(this);
    this.overDirty = true;
    this.kick();
  }

  /**
   * Bewegungen werden zusammengefasst: nie mehr als ein Auftrag unterwegs, höchstens ein wartender, die letzte Bewegung gewinnt.
   * `stamp` ist die Zeit des Zeigerereignisses (für die Messung Zeiger → Overlay).
   */
  send(ev: InputEv, stamp?: number): Promise<void> {
    if (stamp !== undefined) this.stamps.set(ev, stamp);
    if (ev.kind === "move") this.noteMove(ev);
    const last = this.queue[this.queue.length - 1];
    if (ev.kind === "move" && last && last.kind === "move") this.queue[this.queue.length - 1] = ev;
    else this.queue.push(ev);
    return this.pump();
  }

  private async pump(): Promise<void> {
    if (this.inflight) return;
    this.inflight = true;
    try {
      while (this.queue.length) {
        const ev = this.queue.shift()!;
        const t = performance.now();
        this.perf.countIpc(t);
        let out: InputOut;
        try {
          out = await core.input(ev);
        } catch (e) {
          // ein Fehler des Kerns darf die Warteschlange nicht für immer sperren
          console.error("input", e);
          continue;
        }
        pushCapped(this.metrics.rtt, performance.now() - t);
        pushCapped(this.metrics.coreUs, out.core_us);
        this.noteAnswer(ev);
        this.pendingStamp = this.stamps.get(ev) ?? 0;
        try {
          await this.apply(ev, out);
        } catch (e) {
          // ein Fehler beim Übernehmen der Antwort (z. B. Nachladen) lässt die übrigen Eingaben nicht liegen
          console.error("apply", e);
        }
      }
    } finally {
      this.inflight = false;
    }
  }

  /** Art und Text des Fangpunkts (vom Kern); `null`, wenn es keinen gibt. */
  snapInfo(): { kind: SnapKind; label: string } | null {
    if (this.altDown && this.snapPt && this.snapKind === "free") return { kind: "free", label: "Frei (Alt)" };
    if (!this.snapPt || !this.snapKind) return null;
    return { kind: this.snapKind, label: SNAP_LABEL[this.snapKind] };
  }

  /** Eine Bewegung geht an den Kern: zählen; bleibt die Antwort aus, schaltet nach 250 ms das Fadenkreuz auf den Windows-Zeiger zurück. */
  private noteMove(ev: InputEv) {
    this.seqs.set(ev, ++this.moveSeq);
    if (!this.pendingSince) this.pendingSince = performance.now();
    this.armStale(STALE_MS + 10);
  }

  /** Nach `ms` prüfen, ob der Kern noch antwortet; kam zwischendurch eine Teilantwort, später noch einmal (sonst bliebe der Windows-Zeiger aus). */
  private armStale(ms: number) {
    if (this.staleTimer) return;
    this.staleTimer = window.setTimeout(() => {
      this.staleTimer = 0;
      if (this.answeredSeq === this.moveSeq) return;
      this.overDirty = true;
      this.kick();
      const wait = STALE_MS + 10 - (performance.now() - this.pendingSince);
      if (this.pendingSince > 0 && wait > 0) this.armStale(wait);
    }, ms);
  }

  private noteAnswer(ev: InputEv) {
    const n = this.seqs.get(ev);
    if (n === undefined) return;
    this.answeredSeq = n;
    // die ältesten unbeantworteten Bewegungen sind beantwortet: was noch wartet, ist jünger
    this.pendingSince = n === this.moveSeq ? 0 : performance.now();
  }

  /** Der Kern antwortet nicht (seit mehr als 250 ms keine Antwort auf eine Bewegung). */
  isStale(now: number): boolean {
    return this.pendingSince > 0 && this.answeredSeq !== this.moveSeq && now - this.pendingSince > STALE_MS;
  }

  /** Zeigt das Blatt gerade das eigene Fadenkreuz (Zeichenwerkzeug, Zeiger über einem Blatt, Kern antwortet)? */
  crosshairShown(now: number): boolean {
    return this.crosshair !== "aus" && this.tool !== "select" && this.inside && this.overPage >= 0 && !this.pan && !this.sim.active && !this.isStale(now);
  }

  /** Zeiger des Werkzeugs (vom Kern gemeldet); über dem Blatt ersetzt ihn das Fadenkreuz. */
  setBaseCursor(cursor: string) {
    if (this.baseCursor === cursor) return;
    this.baseCursor = cursor;
    this.overDirty = true;
    this.kick();
  }

  /** Windows-Zeiger über dem Blatt ein- oder ausblenden: aus nur, solange das Fadenkreuz ihn ersetzt. */
  updateCursor(now: number) {
    if (this.pan) return;
    // neben dem Blatt gibt es keinen Platz: die Vorschau reicht hinaus, oder ein Zeichenwerkzeug steht neben jeder Seite
    const blocked = this.offSheet || (this.tool !== "select" && this.inside && this.overPage < 0 && !this.sim.active);
    const want = blocked ? "not-allowed" : this.crosshairShown(now) ? "none" : this.baseCursor;
    if (this.over.style.cursor !== want) this.over.style.cursor = want;
  }

  async apply(ev: InputEv, out: InputOut) {
    await applyInput(this, ev, out);
  }

  /** Wartet, bis alle sichtbaren Blätter gezeichnet sind. */
  async settle(): Promise<void> {
    for (let i = 0; i < 600; i++) {
      await new Promise((r) => requestAnimationFrame(() => r(null)));
      if (!this.dirty && !this.raf && !this.cam.busy && !this.sharpTimer && !this.pages.some((p) => p.loading)) return;
    }
  }
}
