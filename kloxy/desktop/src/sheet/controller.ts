// Sheet view: all pages one below the other (flowing), the camera only here (no round trip to the core),
// image cache per page and revision, above it an overlay layer for hover, selection and dragging.
// The class holds state and camera; drawing, input, simulation and cache are in the neighbouring files
// (overlay.ts, overlayLayers.ts, pointer.ts, simLayer.ts, pageCache.ts). Other parts of the UI import through `index.ts`.

import { core, type AiPointer, type DragOut, type InputEv, type InputOut, type LineMark, type PageInfo, type PlacePlan } from "../ipc";
import type { Goto } from "../ipc_edit";
import type { RevMark, RevMarks, SimView } from "../check/ipc";
import type { ContextMenu, Crosshair, GridStyle } from "../settings/ipc";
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
import { enqueue } from "./inputQueue";
import { LABEL_H, MARGIN, anchorScroll, contentHeight, contentWidth, maxScroll, nearestSlot, sheetAt, slots } from "./pageLayout";
import { pushCapped, type Anchor, type Loaded, type Metrics, type Slot } from "./types";

/** If the core does not answer a move for this long, the Windows pointer comes back (ms) */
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
  /** render at most this many pages per frame, so scrolling stays smooth */
  rendersPerFrame = 1;
  /** load missing pages itself (off in a measuring run until it has fetched the pages) */
  autoLoad = true;
  hover = new Set<number>();
  /** fades of hover and selection (progress per object); drawn in overlay.ts */
  hoverFade = new FadeSet<number>(80);
  selFade = new FadeSet<number>(100);
  fadeHoverPage = -1;
  fadeSelPage = -1;
  /** timer of the fades in the overlay */
  fx = new Clock();
  /** snap mark as it is drawn now: always at the snap point `snapPt`, without gliding (only for measuring and checks) */
  snapShown: { page: number; x: number; y: number } | null = null;
  /** opacity of the labels at the pointer (0 in fast movement) */
  labelA = 0;
  /** pointer: last spot on the page, speed (px/ms), time of the last move */
  ptr: { page: number; x: number; y: number } | null = null;
  ptrSpeed = 0;
  ptrT = 0;
  ptrPx: { x: number; y: number; t: number } | null = null;
  /** the pointer is over the view */
  inside = false;
  /** time of the last wheel event (notches come one by one, a touchpad streams densely) */
  wheelT = 0;
  /** panning with the middle button runs: pointer, last spot, previous cursor and the last samples for coasting */
  pan: { id: number; x: number; y: number; cursor: string; s: { t: number; x: number; y: number }[] } | null = null;
  get panning() {
    return !!this.pan;
  }
  private settleTimer = 0;
  /** camera: targets and step per frame (camera.ts) */
  cam = new CameraMotion();
  /** Entwickler-Anzeige (Strg+Umschalt+F9) */
  perf = new PerfMeter();
  /** time of the last zoom change by a gesture; while it is recent the stretched image stays */
  zoomT = 0;
  private sharpTimer = 0;
  selection = new Set<number>();
  selPage = -1;
  drag: DragOut | null = null;
  dragPage = -1;
  hiddenKey = "";
  metrics: Metrics = { rtt: [], coreUs: [], overlayMs: [], renderMs: [], frameMs: [] };
  onChange: () => void = () => {};
  /** the current page (middle of the view) has changed */
  onPage: (num: number) => void = () => {};
  onPointer: (p: { page: number; x: number; y: number } | null) => void = () => {};
  private ptrOut: { page: number; x: number; y: number } | null = null;
  private ptrQueued = false;
  /** Reports the pointer spot to the UI, at most once per frame (the status bar need not redraw on every move). */
  reportPointer(p: { page: number; x: number; y: number } | null) {
    this.ptr = p;
    this.ptrOut = p;
    this.ptrQueued = true;
    this.kick();
  }
  onSelection: (count: number, page: number) => void = () => {};
  /** message and state from the core after an input */
  onKernel: (message: string, flags: InputOut["flags"]) => void = () => {};
  /** the schematic changed through a pointer action */
  onCommitted: () => void = () => {};
  /** this view reloaded changed pages itself (pointer action, cabinet): the other tabs too */
  onRefreshed: (changed: number[], gen: number) => void = () => {};
  /** Blatt-Tab: zeigt jetzt dieses Blatt (Sprung, Bild ab) */
  onOnly: (num: number) => void = () => {};
  /** all pages of the project; a page tab shows only `only` of them */
  catalog: PageInfo[] = [];
  only: number | null = null;
  onAskText: () => void = () => {};
  /** click on a field of the title block: open the dialog (command from the core) */
  onOpenCommand: (id: string) => void = () => {};
  /** click on an editable field of the title block: open an input field over it */
  onEditField: (f: NonNullable<InputOut["edit_field"]>, page: number) => void = () => {};
  /** field of the title block under the pointer */
  formField: InputOut["field"] = null;
  onEditText: (idx: number, text: string) => void = () => {};
  /** double click or Ctrl+click on a reference: the core asks for a jump */
  onGoto: (g: Goto) => void = () => {};
  /** frame that lights up briefly after a jump (page, frame, start time) */
  flash: { page: number; rect: [number, number, number, number]; t0: number; born: number } | null = null;
  /** marked pins of the multi-wire */
  marks: [number, number][] = [];
  tracks: [number, number, number, number][] = [];
  /** guide lines of the core when placing and moving devices */
  guides: [number, number, number, number][] = [];
  /** Raster zeigen (F7) */
  showGrid = false;
  // ---------- Look from the settings ----------
  /** shape of the grid: dots, crosses or lines */
  gridStyle: GridStyle = "punkte";
  /** grid step of the settings in points; 0 = the page's */
  gridStep = 0;
  /** columns of the form as guide lines */
  showPaths = false;
  /** the wheel goes page by page (setting "Seite") instead of flowing */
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
  /** Right click in the select tool: the core has selected and gives the menu; the UI shows it at the pointer. */
  onContext: (menu: ContextMenu, at: { x: number; y: number }) => void = () => {};
  /** mouse side buttons: back (true) and forward (false) in the history */
  onNavButton: (back: boolean) => void = () => {};
  setShowGrid(on: boolean) {
    if (on === this.showGrid) return;
    this.showGrid = on;
    this.overDirty = true;
    this.kick();
  }
  // ---------- Schema einschalten, Revisionsmarken, Bereich ----------
  /** simulation on (colouring of the pages, clicks operate devices); the state is in `SimLayer` */
  sim = new SimLayer();
  /** click with the simulation on: page, page point, tolerance, Alt (force the contact) */
  onSimClick: (page: number, x: number, y: number, tol: number, force: boolean) => void = () => {};
  /** changes of the revision as colour marks (per page) */
  revMarks = new Map<number, RevMark[]>();
  /** area that "Bereich prüfen" looks at */
  areaBox: { page: number; rect: [number, number, number, number] } | null = null;

  /** Sets the colouring of the pages (`null` or off: none). */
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

  /** autoconnect: proposed wires on `autoPage` (Enter draws them). */
  autoLinks: [number, number, number, number][] = [];
  autoPage = -1;
  /** grips of the selected wires */
  handles: [[number, number], number][] = [];
  /** anchor points of the selected devices (pins, frame corners) and the grip under the pointer, from the core */
  grips: [[number, number], number][] = [];
  gripHover: [number, number] | null = null;
  /** array: step and number of copies */
  arrayPlan: [[number, number], number] | null = null;
  /** note beside the snap point: length and angle of the wire */
  hint = "";
  /** the preview reaches beyond the page (from the core): red, lock cursor, a click would be rejected */
  offSheet = false;
  /** marks of the wire preview (start, junction, end at a pin, crossing) on `overlayPage` */
  lineMarks: LineMark[] = [];
  /** hover in the select tool: ends of the wire and pins of the device (open or connected) and a line of info */
  hoverMarks: LineMark[] = [];
  hoverText = "";
  /** current tool (for the cursor) */
  tool = "select";
  rubber: InputOut["rubber"] = null;
  preview: [number, number, number, number][] = [];
  snapPt: [number, number] | null = null;
  /** kind of the snap point, reported by the core */
  snapKind: SnapKind | null = null;
  /** the pointer is over this page (-1: over none) */
  overPage = -1;
  // ---------- Fadenkreuz ----------
  /** crosshair in the drawing tools: small, full or off (setting) */
  crosshair: Crosshair = "klein";
  /** patch of grid dots at the crosshair while the grid is off (setting) */
  localGrid = true;
  /** acquired tracking points (from the core, on `overlayPage`): small crosses in the image */
  acquired: [number, number][] = [];
  /** Alt held: the core does not snap, the pointer is free */
  altDown = false;
  altAttached = false;
  /** timer for "pointer rests" (reports a tracking point to acquire after about 300 ms) */
  dwellTimer = 0;
  /** cursor the tool shows otherwise (arrow or cross); the crosshair replaces it over the page */
  private baseCursor = "default";
  /** counters of sent moves and the last answered one; time since the oldest move is without answer */
  moveSeq = 0;
  answeredSeq = 0;
  pendingSince = 0;
  private seqs = new WeakMap<InputEv, number>();
  private staleTimer = 0;
  overlayPage = -1;
  /** ghost image of the symbol being placed (around the insertion point) */
  ghost: Item[] | null = null;
  /** symbol tool: the plan of the click (connecting, pins, tag) and the ghost image with the tag of the preview */
  placePlan: PlacePlan | null = null;
  /** field feeder: what a click placed (device, terminals), from the core */
  feederPlan: InputOut["feeder"] = null;
  private ghostFor = "";
  private ghostId = "";
  private ghostTagged: { src: Item[]; tag: string; items: Item[] } | null = null;
  /** last pointer spot in the window (position of the symbol picker) */
  lastClient: { x: number; y: number } | null = null;
  /** page template (description) and its resolved colours for drawing */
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
  /** time stamp of the pointer event whose answer appears next in the overlay */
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
   * Sets the page template (colours, grid, guide lines, selection …); redraws at once. If only the major grid or the glow
   * changes, the page images stay in the cache: they show only the page, grid and glow are in the overlay.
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

  /** Page in the middle of the view */
  currentPage(): number {
    const mid = this.scrollY + this.vh / 2;
    let best = this.pages[0]?.info.num ?? 0;
    for (const s of this.layout()) {
      if (s.top - LABEL_H <= mid) best = s.num;
    }
    return best;
  }

  /** Jumps to the page: as a short camera move, with `smooth = false` at once. A page tab switches its page for it. */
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

  /** Moves the view so that page point `at` is in the middle (camera move); `rect` lights up briefly. */
  focusOn(page: number, at: [number, number], rect: [number, number, number, number] | null) {
    const s = this.layout().find((q) => q.num === page);
    const p = this.pages.find((q) => q.info.num === page);
    if (!s || !p) return;
    const y = s.top + (p.info.paper[3] - at[1]) * this.zoom - this.vh / 2;
    // horizontally only when the content is wider than the view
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

  /** All pages of the project; a page tab takes only its page of them. */
  setPages(pages: PageInfo[]) {
    this.cam.cancel();
    this.catalog = pages;
    const shown = this.only === null ? pages : pages.filter((p) => p.num === this.only);
    this.pages = shown.map((info) => ({ info, data: null, locks: [], pins: [], tok: 0, loading: false, fetchMs: 0, decodeMs: 0 }));
    this.clampScroll();
    this.dirty = true;
    this.kick();
  }

  /** Shows only this page (page tab), fitted whole; `null`: all pages. */
  showOnly(num: number | null) {
    const changed = num !== this.only;
    this.only = num;
    this.setPages(this.catalog);
    if (num !== null) this.fitPage();
    if (changed && num !== null) this.onOnly(num);
  }

  /** Fits the whole page into the view (page tab); without a size (hidden tab) only at the next `resize`. */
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
    // hidden tab: do not take size 0, otherwise zoom and images are wrong afterwards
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

  /** Width of the content: the widest page with margin, at least the view */
  contentWidth(z = this.zoom): number {
    return contentWidth(this.sheets(), z, this.vw);
  }

  /** The pages as the layout needs them. */
  private sheets(): PageInfo[] {
    return this.pages.map((p) => p.info);
  }

  private paperH = (num: number) => this.pages.find((q) => q.info.num === num)?.info.paper[3] ?? 0;

  /**
   * Slots of the pages at zoom `z` and horizontal scroll `sx` (default: the drawn state). Pages stand one below the other,
   * narrower ones centred on the widest. The result for the drawn state is cached while nothing changes.
   */
  layout(z = this.zoom, sx = this.scrollX): Slot[] {
    const live = z === this.zoom && sx === this.scrollX;
    const lay = this.lay;
    if (live && lay && lay.z === z && lay.sx === sx && lay.vw === this.vw && lay.infos.length === this.pages.length && lay.infos.every((i, k) => i === this.pages[k].info)) return lay.slots;
    const out = slots(this.sheets(), z, sx, this.vw);
    if (live) this.lay = { z, sx, vw: this.vw, infos: this.pages.map((p) => p.info), slots: out };
    return out;
  }

  contentHeight(z = this.zoom): number {
    return contentHeight(this.sheets(), z);
  }

  /** Fits the page width: at once, with `smooth` as a camera move around the middle of the view. */
  fitWidth(smooth = false) {
    const maxW = Math.max(...this.pages.map((p) => p.info.paper[2]), 1);
    const z = (this.vw - 2 * MARGIN) / maxW;
    if (smooth) this.zoomFly(z);
    else this.setZoom(z);
  }

  clampZoom(z: number) {
    return Math.min(8, Math.max(0.1, z));
  }

  /** Anchor for a zoom at a screen spot: the page under it (otherwise the nearest one). */
  anchorAt(ax: number, ay: number): Anchor | null {
    const hit = this.pageAt(ax, ay);
    if (hit) return { num: hit.num, px: hit.x, py: hit.y, ax, ay };
    const best = nearestSlot(this.layout(), this.scrollY, ay);
    const p = best && this.pages.find((q) => q.info.num === best!.num);
    if (!best || !p) return null;
    return { num: best.num, px: (ax - best.left) / this.zoom, py: p.info.paper[3] - (ay - (best.top - this.scrollY)) / this.zoom, ax, ay };
  }

  /** Sets zoom `z` and places the view so that the anchor's page point stays at its screen spot. */
  private placeAt(z: number, a: Anchor) {
    const slot = this.layout(z, 0).find((q) => q.num === a.num);
    const p = this.pages.find((q) => q.info.num === a.num);
    this.zoom = z;
    if (slot && p) ({ x: this.scrollX, y: this.scrollY } = anchorScroll(slot, p.info.paper[3], z, a));
  }

  /** One step of a running zoom (from camera.ts): the anchor stays fixed, the page is stretched instead of rasterised again. */
  zoomLive(z: number, a: Anchor, gesture: boolean) {
    this.placeAt(this.clampZoom(z), a);
    this.clampScroll();
    if (gesture) this.markZoomGesture();
    this.dirty = true;
    this.overDirty = true;
  }

  /** The stretched image stays until the zoom rests briefly; then it is rasterised sharp again. */
  private markZoomGesture() {
    this.zoomT = performance.now();
    window.clearTimeout(this.sharpTimer);
    this.sharpTimer = window.setTimeout(() => {
      this.sharpTimer = 0;
      this.dirty = true;
      this.kick();
    }, SHARP_MS + 12);
  }

  /** Sets the zoom at once (test bench, program start); the point under `anchor` (default: middle) stays fixed. */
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

  /** Wheel zoom: target = current target times `factor`, the image approaches in about 140 ms; several notches add up. */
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

  /** Touchpad pinch and fine wheel steps: direct, without approach (the gesture is already fine). */
  pinchZoom(factor: number, anchor: { x: number; y: number }) {
    this.cam.takeOver();
    const a = this.anchorAt(anchor.x, anchor.y);
    if (!a) return;
    this.zoomLive(this.zoom * factor, a, true);
    this.onChange();
    this.settleSoon();
    this.kick();
  }

  /** After direct gestures (touchpad) wait briefly, then report the pointer again. */
  private settleSoon() {
    window.clearTimeout(this.settleTimer);
    this.settleTimer = window.setTimeout(() => {
      this.settleTimer = 0;
      if (!this.cam.busy) this.camSettled();
    }, 140);
  }

  /** Camera move to zoom `z` around the middle of the view (whole page). */
  zoomFly(z: number) {
    z = this.clampZoom(z);
    const far = Math.abs(Math.log(z / this.zoom));
    const a = this.anchorAt(this.vw / 2, this.vh / 2);
    if (!a || reducedMotion() || far < 0.002) return this.setZoom(z);
    this.cam.takeOver();
    this.cam.zoomAnim = { z0: this.zoom, z1: z, a, t0: performance.now(), dur: Math.min(DUR.slow + 140, DUR.slow + far * 90), ease: EASE.inOut };
    this.kick();
  }

  /** Camera move to a scroll position (page jump, focus); the duration grows with the distance. */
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
    // load the target right away, so it is not white on arrival (the pages in between load only after the move)
    if (this.autoLoad) for (const s of this.layout()) if (s.top + s.h > y && s.top - LABEL_H < y + this.vh) void this.load(s.num);
    this.kick();
  }

  /** Scrolls by `dx`, `dy` (wheel): notches glide to the target, fine values (touchpad) act at once. */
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

  /** Largest scroll (right, down) for the current size of content and view. */
  maxScroll() {
    return maxScroll(this.contentWidth(), this.contentHeight(), this.vw, this.vh);
  }

  clampScroll() {
    const m = this.maxScroll();
    this.scrollX = Math.max(0, Math.min(this.scrollX, m.x));
    this.scrollY = Math.max(0, Math.min(this.scrollY, m.y));
  }

  /** Scrolls at once (program start, test bench); ends running moves. */
  scrollTo(y: number, x = this.scrollX) {
    this.cam.cancel();
    this.scrollX = x;
    this.scrollY = y;
    this.clampScroll();
    this.dirty = true;
    this.overDirty = true;
    this.kick();
  }

  /** Switches the developer display on and off (Ctrl+Shift+F9). */
  togglePerf() {
    this.perf.reset();
    this.perf.toggle(this.over.parentElement!, () => `Zoom ${this.zoom.toFixed(2)}  Bilder ${Math.round((this.cachePx * 4) / 1048576)} MB  Pixel ${this.base.width}x${this.base.height}`);
  }

  /** Click from outside at a window spot (symbol dragged from the picker onto the page); `true` if a page is there. */
  clickAtClient(x: number, y: number, alt = false): boolean {
    return clickAt(this, x, y, alt);
  }

  /** Reports the pointer spot again (after rotating the symbol: plan and ghost image then match at once). */
  resendPointer() {
    repeatPointer(this);
  }

  /** The camera came to rest: find the object under the resting pointer again (hover is right again after zooming). */
  camSettled() {
    this.dirty = true;
    repeatPointer(this);
  }

  /** Page and page point under a screen spot */
  pageAt(x: number, y: number): { num: number; x: number; y: number; paperH: number } | null {
    return sheetAt(this.layout(), this.paperH, this.scrollY, this.zoom, x, y);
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
      // a newer request (or "refresh") overtook us: drop the result
      if (tok !== p.tok) return p;
      p.decodeMs = performance.now() - t1;
      p.fetchMs = t1 - t0;
      p.data = data;
      p.locks = locks;
      p.pins = pins;
      // an image made during loading with the new revision but the old data is stale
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
      // not all visible pages drawn yet (one page per frame): go on in the next frame
      this.dirty = true;
      this.kick();
    } else if (moving) this.kick();
    if (!again && !moving) this.lastFrame = 0;
  }

  /** The stretched image stays: a zoom runs or was only just now. */
  private holdSharp(now: number): boolean {
    return this.cam.zoomBusy || now - this.zoomT < SHARP_MS;
  }

  /** Base layer; returns true while pages are still missing. */
  drawBase(): boolean {
    this.dirty = false;
    const ctx = this.bctx;
    const hold = this.holdSharp(performance.now());
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = this.theme.bg;
    ctx.fillRect(0, 0, this.base.width, this.base.height);
    // there is no room beside the page: the ground is hatched grey (moves with the page, the pages cover it)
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
      // paper edge, so the dark page stands out from the ground
      ctx.strokeStyle = this.theme.line;
      ctx.lineWidth = 1;
      ctx.strokeRect(s.left - 0.5, top - 0.5, s.w + 1, s.h + 1);
      if (!p.data) {
        ctx.fillStyle = this.look.paper;
        ctx.fillRect(s.left, top, s.w, s.h);
        missing = true;
        this.perf.blank++;
        // during a camera move do not load pages it only passes
        if (this.autoLoad && !this.cam.flying) void this.load(s.num);
        continue;
      }
      const hidden = this.dragPage === s.num ? this.hiddenKey : "";
      const gen = p.info.gen;
      let c = this.cache.lookup(s.num, gen, hidden);
      const exact = !!c && Math.abs(c.zoom - this.zoom) < 1e-6;
      const have = c ?? this.cache.any(s.num);
      // when zooming stretch the existing image; rasterise sharp only after rest (only if there is an image at all)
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
        // stretched (zoom runs, revision not rendered yet): existing image without rounding the edges, otherwise they jitter; without an image white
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

  /** Hatching of the ground beside the page: a fine slant every 8 px, in the template's colour; once per template and pixel density. */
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
      // from bottom left to top right, seamless across the tiles (the corners drawn too)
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

  /** Drags devices of the cabinet view with the mouse (see cabinetDrag.ts). */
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

  /** Pointers of the agents (spots of their tool calls from the AI state). */
  agentPtrs = new AgentPointers();

  setAgentPointers(list: AiPointer[]) {
    this.agentPtrs.update(list, performance.now());
    this.overDirty = true;
    this.kick();
  }

  hoverPage = -1;

  // ---------- Eingabe ----------

  /** Frame of the objects `ids` on page `page` (what an AI proposal added); `null` if there are none. */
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

  /** Jumps to the AI proposal: load the page, put the view on its objects, light up the area. */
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

  /** page the drag started on (-1: none) */
  downPage = -1;

  /** AI proposal: these objects on this page are new from it, they are drawn green (the user's new things beside them are not). */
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

  /** Symbol tool: keeps the ghost image ready in the plan's pose (reloads when rotated or mirrored). */
  ensurePlaceGhost(p: PlacePlan) {
    const key = ghostKey(p.id, p.rot, p.mirror);
    if (key === this.ghostFor) return;
    // another symbol: the old ghost image does not stand under the new plan for a moment (rotated, the old image stays until the new one)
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
   * Shows the ghost image of a just chosen symbol (unrotated) ahead while the core's plan is still missing. If the plan
   * already has the symbol in its pose (R pressed before this image arrived), its image stays.
   */
  seedGhost(id: string, items: Item[] | null) {
    if (this.ghostFor.startsWith(`${id}|`) || this.placePlan?.id === id) return;
    this.ghostId = id;
    this.setGhost(items);
  }

  /** Ghost image of the symbol tool with the tag of the preview (from the cache while nothing changes). */
  placeGhostItems(): Item[] | null {
    const g = this.ghost;
    const tag = this.placePlan?.tag ?? "";
    if (!g) return null;
    if (this.ghostTagged?.src !== g || this.ghostTagged.tag !== tag) this.ghostTagged = { src: g, tag, items: withTag(g, tag) };
    return this.ghostTagged.items;
  }

  /** Esc or right click: cancels the running operation. */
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

  /** Enter or right click with shapes: finishes a polygon or curve. */
  finish() {
    void this.send({ kind: "finish", page: this.overlayPage, x: 0, y: 0, tol: 1 });
  }

  /** Tab: the wire runs the other way first. */
  flip() {
    void this.send({ kind: "flip", page: this.overlayPage, x: 0, y: 0, tol: 1 });
  }

  /** New revision in the page list, also for pages a page tab does not show now: if it switches there, the
   * new revision counts (the revision keys the rasterised images, an old one showed the old image). */
  noteGen(changed: number[], gen: number) {
    if (changed.some((n) => this.catalog.some((p) => p.num === n && p.gen !== gen))) this.catalog = this.catalog.map((p) => (changed.includes(p.num) ? { ...p, gen } : p));
  }

  /** Pages changed (command, undo): drop the cache, reload the visible ones at once. */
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
    // grips and anchor points belong to the old revision (deleted, moved, rotated): away, and fetch new ones from the core at once
    this.grips = [];
    this.handles = [];
    this.gripHover = null;
    repeatPointer(this);
    this.overDirty = true;
    this.kick();
  }

  /**
   * Moves are merged: never more than one request in flight, at most one waiting, the last move wins.
   * `stamp` is the time of the pointer event (for measuring pointer → overlay).
   */
  send(ev: InputEv, stamp?: number): Promise<void> {
    if (stamp !== undefined) this.stamps.set(ev, stamp);
    if (ev.kind === "move") this.noteMove(ev);
    enqueue(this.queue, ev);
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
          // an error of the core must not block the queue for good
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
          // an error while taking the answer (e.g. reloading) does not leave the other inputs lying
          console.error("apply", e);
        }
      }
    } finally {
      this.inflight = false;
    }
  }

  /** Kind and text of the snap point (from the core); `null` if there is none. */
  snapInfo(): { kind: SnapKind; label: string } | null {
    if (this.altDown && this.snapPt && this.snapKind === "free") return { kind: "free", label: "Frei (Alt)" };
    if (!this.snapPt || !this.snapKind) return null;
    return { kind: this.snapKind, label: SNAP_LABEL[this.snapKind] };
  }

  /** A move goes to the core: count it; if the answer stays out, the crosshair switches back to the Windows pointer after 250 ms. */
  private noteMove(ev: InputEv) {
    this.seqs.set(ev, ++this.moveSeq);
    if (!this.pendingSince) this.pendingSince = performance.now();
    this.armStale(STALE_MS + 10);
  }

  /** After `ms` check whether the core still answers; if a partial answer came in between, again later (otherwise the Windows pointer would stay off). */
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
    // the oldest unanswered moves are answered: what still waits is younger
    this.pendingSince = n === this.moveSeq ? 0 : performance.now();
  }

  /** The core does not answer (no answer to a move for more than 250 ms). */
  isStale(now: number): boolean {
    return this.pendingSince > 0 && this.answeredSeq !== this.moveSeq && now - this.pendingSince > STALE_MS;
  }

  /** Does the page show its own crosshair now (drawing tool, pointer over a page, the core answers)? */
  crosshairShown(now: number): boolean {
    return this.crosshair !== "aus" && this.tool !== "select" && this.inside && this.overPage >= 0 && !this.pan && !this.sim.active && !this.isStale(now);
  }

  /** Cursor of the tool (reported by the core); over the page the crosshair replaces it. */
  setBaseCursor(cursor: string) {
    if (this.baseCursor === cursor) return;
    this.baseCursor = cursor;
    this.overDirty = true;
    this.kick();
  }

  /** Shows or hides the Windows pointer over the page: off only while the crosshair replaces it. */
  updateCursor(now: number) {
    if (this.pan) return;
    // there is no room beside the page: the preview reaches beyond, or a drawing tool stands beside every page
    const blocked = this.offSheet || (this.tool !== "select" && this.inside && this.overPage < 0 && !this.sim.active);
    const want = blocked ? "not-allowed" : this.crosshairShown(now) ? "none" : this.baseCursor;
    if (this.over.style.cursor !== want) this.over.style.cursor = want;
  }

  async apply(ev: InputEv, out: InputOut) {
    await applyInput(this, ev, out);
  }

  /** Waits until all visible pages are drawn. */
  async settle(): Promise<void> {
    for (let i = 0; i < 600; i++) {
      await new Promise((r) => requestAnimationFrame(() => r(null)));
      if (!this.dirty && !this.raf && !this.cam.busy && !this.sharpTimer && !this.pages.some((p) => p.loading)) return;
    }
  }
}
