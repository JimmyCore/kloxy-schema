// Sheet view: all pages one below the other (flowing), the camera only here (no round trip to the core),
// image cache per page and revision, above it an overlay layer for hover, selection and dragging.
// The class holds the state and delegates its work to the neighbouring files: viewLayout.ts (slots, content size),
// viewport.ts (size, zoom, scroll), navigation.ts (jumps, shown pages), pageLoader.ts (page data), baseLayer.ts (base layer),
// coreLink.ts (inputs to the core), cursor.ts, ghost.ts, look.ts, and overlay.ts, overlayLayers.ts, pointer.ts, simLayer.ts,
// pageCache.ts. Other parts of the UI import through `index.ts`.

import type { AiPointer, DragOut, InputEv, InputOut, LineMark, PageInfo, PlacePlan } from "../ipc";
import type { Goto } from "../ipc_edit";
import type { RevMark, RevMarks, SimView } from "../check/ipc";
import type { ContextMenu, Crosshair, GridStyle } from "../settings/ipc";
import type { Item } from "./decode";
import { AgentPointers } from "./agentPointer";
import { drawBaseLayer, HatchGround } from "./baseLayer";
import { CabinetDrag } from "./cabinetDrag";
import { CameraMotion } from "./camera";
import { coreStale, InputLink } from "./coreLink";
import { crosshairShownAt, setBaseCursorOf, snapInfoOf, updateCursorAt } from "./cursor";
import { ensurePlaceGhostView, GhostMemo, placeGhostItemsOf, seedGhostView, setGhostView } from "./ghost";
import { setLookView, setSheetThemeView, type LookSettings } from "./look";
import { Clock, FadeSet } from "./motion";
import { focusOnView, focusProposalView, proposalBoxOf, scrollToPageView, setPagesView, showOnlyView, stepPageView } from "./navigation";
import { PerfMeter } from "./perf";
import type { SnapKind } from "./snapKind";
import { drawOverlay as paintOverlay } from "./overlay";
import { PageCache, ResidentPages } from "./pageCache";
import { releasePages, clearCacheView, loadPage, noteGenView, refreshView } from "./pageLoader";
import { applyInput, attachPointer, clearDwell, clickAt, repeatPointer } from "./pointer";
import type { Look } from "./render";
import { LEITWARTE, lookOf, resolveSheetTheme, type SheetPalette, type SheetTheme } from "./sheetTheme";
import { SimLayer } from "./simLayer";
import { readUiFont } from "./theme";
import { pushCapped, type Anchor, type Loaded, type Metrics, type Slot } from "./types";
import { anchorAtOf, clampScrollOf, contentHeightOf, contentWidthOf, currentPageOf, layoutOf, maxScrollOf, pageAtOf } from "./viewLayout";
import { clampZoom, fitPageView, fitWidthView, flyToView, pinchZoomView, pixelRatio, resizeView, scrollByView, scrollToView, setZoomView, zoomByView, zoomFlyView, zoomLiveView } from "./viewport";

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
  dpr = pixelRatio();
  /** image cache per page */
  cache = new PageCache();
  resident = new ResidentPages();
  suspended = false;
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
  /** timer that reports the pointer again after direct gestures (viewport.ts) */
  settleTimer = 0;
  /** camera: targets and step per frame (camera.ts) */
  cam = new CameraMotion();
  /** developer display (Ctrl+Shift+F9) */
  perf = new PerfMeter();
  /** time of the last zoom change by a gesture; while it is recent the stretched image stays */
  zoomT = 0;
  /** timer that rasterises sharp again after a zoom gesture (viewport.ts) */
  sharpTimer = 0;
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
  /** page tab: now shows this page */
  onOnly: (num: number) => void = () => {};
  /** all pages of the project; a page tab shows only `only` of them */
  catalog: PageInfo[] = [];
  only: number | null = null;
  onAskText: () => void = () => {};
  onAskField: () => void = () => {};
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
  /** show the grid (F7) */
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
  setLook(l: LookSettings) {
    setLookView(this, l);
  }
  /** Right click in the select tool: the core has selected and gives the menu; the UI shows it at the pointer. */
  onContext: (menu: ContextMenu, at: { x: number; y: number }) => void = () => {};
  /** mouse side buttons: back (true) and forward (false) in the history */
  onNavButton: (back: boolean) => void = () => {};
  setShowGrid(on: boolean) {
    if (on === this.showGrid) return;
    this.showGrid = on;
    this.dirty = true;
    this.overDirty = true;
    this.kick();
  }
  // ---------- Simulation, revision marks, area ----------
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
    this.dirty = true;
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
  // ---------- Crosshair ----------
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
  /** cursor the tool shows otherwise (arrow or cross); the crosshair replaces it over the page (cursor.ts) */
  baseCursor = "default";
  /** counters of sent moves and the last answered one; time since the oldest move is without answer (coreLink.ts) */
  moveSeq = 0;
  answeredSeq = 0;
  pendingSince = 0;
  overlayPage = -1;
  /** ghost image of the symbol being placed (around the insertion point) */
  ghost: Item[] | null = null;
  /** symbol tool: the plan of the click (connecting, pins, tag) and the ghost image with the tag of the preview */
  placePlan: PlacePlan | null = null;
  /** field feeder: what a click placed (device, terminals), from the core */
  feederPlan: InputOut["feeder"] = null;
  /** what the ghost image was made for (ghost.ts) */
  ghostMemo = new GhostMemo();
  /** last pointer spot in the window (position of the symbol picker) */
  lastClient: { x: number; y: number } | null = null;
  /** page template (description) and its resolved colours for drawing */
  sheetDef: SheetTheme = LEITWARTE;
  themeOpts: { major: boolean; every: number | null; glow: boolean | null } = { major: true, every: null, glow: null };
  theme: SheetPalette = resolveSheetTheme(LEITWARTE, { ...this.themeOpts, font: readUiFont() });
  look: Look = lookOf(LEITWARTE);
  private shownPage = -1;
  private raf = 0;
  private lastFrame = 0;
  /** the queue of inputs to the core */
  link = new InputLink(this);
  /** time stamp of the pointer event whose answer appears next in the overlay */
  pendingStamp = 0;
  /** cached slots of the drawn state (viewLayout.ts) */
  lay: { z: number; sx: number; vw: number; pages: Loaded[]; slots: Slot[] } | null = null;
  /** a page tab waits for a size to fit its page (viewport.ts) */
  fitPending = false;
  /** hatching of the ground beside the pages */
  hatch = new HatchGround();

  constructor(base: HTMLCanvasElement, over: HTMLCanvasElement) {
    this.base = base;
    this.over = over;
    this.bctx = base.getContext("2d", { alpha: false })!;
    this.octx = over.getContext("2d")!;
    attachPointer(this);
  }

  setSheetTheme(def: SheetTheme, o: { major?: boolean; every?: number | null; glow?: boolean | null } = {}) {
    setSheetThemeView(this, def, o);
  }

  // ---------- Layout ----------

  /** Page in the middle of the view */
  currentPage(): number {
    return currentPageOf(this);
  }

  /** Width of the content: the widest page with margin, at least the view */
  contentWidth(z = this.zoom): number {
    return contentWidthOf(this, z);
  }

  contentHeight(z = this.zoom): number {
    return contentHeightOf(this, z);
  }

  /** Slots of the pages at zoom `z` and horizontal scroll `sx` (default: the drawn state). */
  layout(z = this.zoom, sx = this.scrollX): Slot[] {
    return layoutOf(this, z, sx);
  }

  /** Page and page point under a screen spot */
  pageAt(x: number, y: number): { num: number; x: number; y: number; paperH: number } | null {
    return pageAtOf(this, x, y);
  }

  /** Anchor for a zoom at a screen spot: the page under it (otherwise the nearest one). */
  anchorAt(ax: number, ay: number): Anchor | null {
    return anchorAtOf(this, ax, ay);
  }

  /** Largest scroll (right, down) for the current size of content and view. */
  maxScroll() {
    return maxScrollOf(this);
  }

  clampScroll() {
    clampScrollOf(this);
  }

  // ---------- Pages and navigation ----------

  /** Jumps to the page: as a short camera move, with `smooth = false` at once. A page tab switches its page for it. */
  scrollToPage(num: number, smooth = true) {
    scrollToPageView(this, num, smooth);
  }

  /** Moves the view so that page point `at` is in the middle (camera move); `rect` lights up briefly. */
  focusOn(page: number, at: [number, number], rect: [number, number, number, number] | null) {
    focusOnView(this, page, at, rect);
  }

  stepPage(delta: number) {
    stepPageView(this, delta);
  }

  /** All pages of the project; a page tab takes only its page of them. */
  setPages(pages: PageInfo[]) {
    setPagesView(this, pages);
  }

  /** Shows only this page (page tab), fitted whole; `null`: all pages. */
  showOnly(num: number | null) {
    showOnlyView(this, num);
  }

  /** Frame of the objects `ids` on page `page` (what an AI proposal added); `null` if there are none. */
  proposalBox(page: number, ids: number[]): [number, number, number, number] | null {
    return proposalBoxOf(this, page, ids);
  }

  /** Jumps to the AI proposal: load the page, put the view on its objects, light up the area. */
  async focusProposal(page: number, ids: number[]): Promise<boolean> {
    return focusProposalView(this, page, ids);
  }

  // ---------- Viewport ----------

  /** Fits the whole page into the view (page tab); without a size (hidden tab) only at the next `resize`. */
  fitPage() {
    fitPageView(this);
  }

  resize(w: number, h: number) {
    resizeView(this, w, h);
  }

  /** Fits the page width: at once, with `smooth` as a camera move around the middle of the view. */
  fitWidth(smooth = false) {
    fitWidthView(this, smooth);
  }

  clampZoom(z: number) {
    return clampZoom(z);
  }

  /** One step of a running zoom (from camera.ts): the anchor stays fixed, the page is stretched instead of rasterised again. */
  zoomLive(z: number, a: Anchor, gesture: boolean) {
    zoomLiveView(this, z, a, gesture);
  }

  /** Sets the zoom at once (test bench, program start); the point under `anchor` (default: middle) stays fixed. */
  setZoom(z: number, anchor?: { x: number; y: number }) {
    setZoomView(this, z, anchor);
  }

  /** Wheel zoom: target = current target times `factor`, the image approaches in about 140 ms; several notches add up. */
  zoomBy(factor: number, anchor?: { x: number; y: number }) {
    zoomByView(this, factor, anchor);
  }

  /** Touchpad pinch and fine wheel steps: direct, without approach (the gesture is already fine). */
  pinchZoom(factor: number, anchor: { x: number; y: number }) {
    pinchZoomView(this, factor, anchor);
  }

  /** Camera move to zoom `z` around the middle of the view (whole page). */
  zoomFly(z: number) {
    zoomFlyView(this, z);
  }

  /** Camera move to a scroll position (page jump, focus); the duration grows with the distance. */
  flyTo(x: number, y: number) {
    flyToView(this, x, y);
  }

  /** Scrolls by `dx`, `dy` (wheel): notches glide to the target, fine values (touchpad) act at once. */
  scrollBy(dx: number, dy: number, smooth: boolean) {
    scrollByView(this, dx, dy, smooth);
  }

  /** Scrolls at once (program start, test bench); ends running moves. */
  scrollTo(y: number, x = this.scrollX) {
    scrollToView(this, y, x);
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

  // ---------- Loading and cache ----------

  async load(num: number, force = false): Promise<Loaded | undefined> {
    return loadPage(this, num, force);
  }

  clearCache() {
    this.sim.cache.clear();
    clearCacheView(this);
  }

  /** New revision in the page list, also for pages a page tab does not show now. */
  noteGen(changed: number[], gen: number) {
    noteGenView(this, changed, gen);
  }

  /** Pages changed (command, undo): drop the cache, reload the visible ones at once. */
  refresh(changed: number[], gen: number) {
    refreshView(this, changed, gen);
  }

  // ---------- Drawing ----------

  setSuspended(value: boolean) {
    if (value === this.suspended) return;
    this.suspended = value;
    if (value) {
      if (this.raf) cancelAnimationFrame(this.raf);
      this.raf = this.lastFrame = 0;
      window.clearTimeout(this.sharpTimer);
      window.clearTimeout(this.settleTimer);
      releasePages(this);
      this.base.width = this.over.width = 0;
    } else {
      this.resize(this.vw, this.vh);
      this.dirty = this.overDirty = true;
      this.kick();
    }
  }

  kick() {
    if (this.suspended) return;
    if (!this.raf) this.raf = requestAnimationFrame((t) => this.frame(t));
  }

  frame(t: number) {
    if (this.dpr !== pixelRatio()) this.resize(this.vw, this.vh);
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

  /** Base layer; returns true while pages are still missing. */
  drawBase(): boolean {
    return drawBaseLayer(this);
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

  // ---------- Input ----------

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
    setGhostView(this, items);
  }

  /** Symbol tool: keeps the ghost image ready in the plan's pose (reloads when rotated or mirrored). */
  ensurePlaceGhost(p: PlacePlan) {
    ensurePlaceGhostView(this, p);
  }

  /** Shows the ghost image of a just chosen symbol (unrotated) ahead while the core's plan is still missing. */
  seedGhost(id: string, items: Item[] | null) {
    seedGhostView(this, id, items);
  }

  /** Ghost image of the symbol tool with the tag of the preview (from the cache while nothing changes). */
  placeGhostItems(): Item[] | null {
    return placeGhostItemsOf(this);
  }

  /** Clear transient feedback immediately, even if the previous click is still in flight. */
  clearLinePreview() {
    clearDwell(this);
    this.preview = [];
    this.lineMarks = [];
    this.snapPt = null;
    this.snapKind = null;
    this.guides = [];
    this.tracks = [];
    this.acquired = [];
    this.hoverMarks = [];
    this.hoverText = "";
    this.hint = "";
    this.offSheet = false;
    this.overDirty = true;
    this.kick();
  }

  /** Esc or right click: cancels the running operation. */
  cancel(kind: "cancel" | "escape" = "cancel") {
    this.cabinet.cancel();
    this.autoLinks = [];
    this.rubber = null;
    this.clearLinePreview();
    this.drag = null;
    this.dragPage = -1;
    this.hiddenKey = "";
    this.downPage = -1;
    this.dirty = true;
    this.overDirty = true;
    void this.send({ kind, page: this.overlayPage, x: 0, y: 0, tol: 1 });
    this.kick();
  }

  /** Array: a typed digit. */
  digit(d: number) {
    void this.send({ kind: "digit", page: this.overlayPage, x: d, y: 0, tol: 1 });
  }

  /** Enter or right click with shapes: finishes a polygon or curve. */
  finish() {
    if (this.tool === "line") this.clearLinePreview();
    void this.send({ kind: "finish", page: this.overlayPage, x: 0, y: 0, tol: 1 });
  }

  /** Tab: the wire runs the other way first. */
  flip() {
    void this.send({ kind: "flip", page: this.overlayPage, x: 0, y: 0, tol: 1 });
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

  /** Sends an input to the core (merged moves, see coreLink.ts). `stamp` is the time of the pointer event. */
  send(ev: InputEv, stamp?: number): Promise<void> {
    return this.link.send(ev, stamp);
  }

  /** Kind and text of the snap point (from the core); `null` if there is none. */
  snapInfo(): { kind: SnapKind; label: string } | null {
    return snapInfoOf(this);
  }

  /** The core does not answer (no answer to a move for more than 250 ms). */
  isStale(now: number): boolean {
    return coreStale(this, now);
  }

  /** Does the page show its own crosshair now (drawing tool, pointer over a page, the core answers)? */
  crosshairShown(now: number): boolean {
    return crosshairShownAt(this, now);
  }

  /** Cursor of the tool (reported by the core); over the page the crosshair replaces it. */
  setBaseCursor(cursor: string) {
    setBaseCursorOf(this, cursor);
  }

  /** Shows or hides the Windows pointer over the page: off only while the crosshair replaces it. */
  updateCursor(now: number) {
    updateCursorAt(this, now);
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
