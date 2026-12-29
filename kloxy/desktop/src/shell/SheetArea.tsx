// The active sheet view receives commands. All tabs share the selection and page revisions.
// The first tab contains all pages. Detached windows keep their own views.

import { ChatCenteredText, FilePlus, FolderOpen, X } from "@phosphor-icons/react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import { applyGoto } from "../commands/edit";
import { execKernel, runCommand } from "../commands/registry";
import { applyToSheet } from "../commands/settings";
import { applySheetTheme } from "../commands/sheetTheme";
import { refreshProject } from "../project/sync";
import { SheetController } from "../sheet";
import { pixelRatio } from "../sheet/viewport";
import { openFieldEditor } from "../sheet/fieldEditor";
import { ALL_ID, docked, isAll, type SheetTab } from "../sheet/tabs";
import { ListGrid } from "../lists/ListGrid";
import { listTitle } from "../lists/listKinds";
import { showSymbol } from "../plant/DeviceTree";
import { applyFlags, refreshSheets, store, useUi, view } from "../state";
import { selectionPatch } from "../selection";
import { openContextMenu, openLocalMenu } from "./ContextMenu";
import { HScroll } from "./HScroll";
import { syncPage } from "../project/projectUi";
import { activateSheetTab, closeSheetTab, detachAtCursor, duplicateSheetTab, moveSheetTab, retargetSheetTab, sheetTabs, useSheetTabs } from "./sheetTabs";

// Edit a form field in place via form.field.
export const fieldEditor = (c: SheetController) => (f: Parameters<SheetController["onEditField"]>[0], page: number) =>
  openFieldEditor(
    c,
    f,
    page,
    async (arg) => {
      const r = await execKernel("form.field", arg);
      return { ok: r.ok, message: r.message };
    },
    (cmd) => runCommand(cmd),
  );

// Only the active view may publish its viewport state.
export function wireSheet(c: SheetController, tabId: string) {
  const active = () => view.sheet === c;
  c.onChange = () => active() && store.set({ zoom: c.zoom });
  c.onPointer = (p) => active() && store.set({ pointer: p });
  c.onCommitted = refreshProject;
  c.onRefreshed = (changed, gen) => refreshSheets(changed, gen, c);
  c.onOnly = (num) => retargetSheetTab(tabId, num);
  c.onAskText = () => store.set({ dialog: "text-new" });
  c.onAskField = () => store.set({ dialog: "field-new" });
  c.onOpenCommand = (id) => runCommand(id);
  c.onEditField = fieldEditor(c);
  c.onEditText = (idx, text) => store.set({ dialog: "text-edit", editText: { idx, text } });
  c.onGoto = applyGoto;
  // Make the page under the menu current for commands without a selection.
  c.onContext = (m, at) => {
    store.set({ page: m.page });
    const item = (label: string, cmd: string) => ({ kind: "item" as const, label, cmd, arg: String(m.page), keys: "", enabled: true, items: [], prompt: null });
    const tab = c.only === null && m.page > 0 ? [{ kind: "sep" as const, label: "", cmd: "", arg: null, keys: "", enabled: false, items: [], prompt: null }, item("In neuem Tab öffnen", "ui.tab"), item("In neuem Fenster öffnen", "ui.tabwin")] : [];
    openContextMenu({ ...m, items: [...m.items, ...tab] }, at);
  };
  c.onNavButton = (back) => runCommand(back ? "nav.back" : "nav.forward");
  // Share one selection across all tabs.
  c.onSelection = (n, page) => {
    store.set(selectionPatch(c.selection, page));
    for (const o of view.all) {
      if (o === c) continue;
      if (o.selPage === page && o.selection.size === n && [...c.selection].every(id => o.selection.has(id))) continue;
      o.setSelection([...c.selection], page);
    }
  };
  c.onKernel = (message, flags) => {
    if (message) store.set({ message });
    if (flags) {
      applyFlags(flags);
      for (const o of view.all) {
        if (o.tool !== flags.tool) {
          // Guides and pin markers belong to the previous tool.
          if (o.tool === "line") o.clearLinePreview();
          o.acquired = [];
          o.guides = [];
          o.feederPlan = null;
          o.hoverMarks = [];
        }
        o.tool = flags.tool;
        if (flags.tool !== "place" && flags.tool !== "feeder" && flags.tool !== "terminal" && flags.tool !== "typical") o.setGhost(null);
        o.setBaseCursor(flags.tool === "select" ? "default" : "crosshair");
      }
    }
  };
  c.onPage = (num) => {
    if (!active()) return;
    store.set({ page: num });
  };
}

// Activate a view and synchronise its page.
export function activate(c: SheetController) {
  view.sheet = c;
  c.onPage(c.currentPage());
  store.set({ zoom: c.zoom });
  void syncPage();
  c.dirty = true;
  c.overDirty = true;
  c.kick();
}

// Main window views by tab ID.
const panes = new Map<string, SheetController>();

// Detached tabs install their own callbacks. Only the initial all-pages tab boots the project.
export function SheetPane({ tab, active, boot, wire }: { tab: SheetTab; active: boolean; boot?: (c: SheetController) => () => void; wire?: (c: SheetController) => void }) {
  const host = useRef<HTMLDivElement>(null);
  const base = useRef<HTMLCanvasElement>(null);
  const over = useRef<HTMLCanvasElement>(null);
  const ctl = useRef<SheetController | null>(null);
  useEffect(() => {
    const c = new SheetController(base.current!, over.current!);
    ctl.current = c;
    c.only = tab.page;
    c.tool = store.get().tool;
    c.setBaseCursor(c.tool === "select" ? "default" : "crosshair");
    view.all.push(c);
    if (wire) wire(c);
    else {
      wireSheet(c, tab.id);
      panes.set(tab.id, c);
    }
    applySheetTheme();
    applyToSheet();
    c.setShowGrid(store.get().showGrid);
    c.setPages(store.get().pages);
    if (tab.page !== null) c.fitPage();
    const resize = () => {
      const r = host.current?.getBoundingClientRect();
      if (r) c.resize(r.width, r.height);
    };
    const ro = new ResizeObserver(resize);
    ro.observe(host.current!);
    // Moving between monitors can change the pixel density without changing the CSS size.
    let density: MediaQueryList;
    const watchScale = () => {
      density?.removeEventListener("change", watchScale);
      density = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
      density.addEventListener("change", watchScale);
      resize();
    };
    watchScale();
    let paper = store.get().paperDark;
    const unsub = store.subscribe(() => {
      const d = store.get().paperDark;
      if (d !== paper) {
        paper = d;
        applySheetTheme();
      }
    });
    const stop = boot?.(c);
    return () => {
      c.setSuspended(true);
      stop?.();
      unsub();
      ro.disconnect();
      density.removeEventListener("change", watchScale);
      view.all = view.all.filter((o) => o !== c);
      if (view.sheet === c) view.sheet = null;
      if (panes.get(tab.id) === c) panes.delete(tab.id);
      ctl.current = null;
    };
  }, []);
  // A saved tab ID may refer to a different project.
  useEffect(() => {
    const c = ctl.current;
    if (c && c.only !== tab.page) c.showOnly(tab.page);
  }, [tab.page]);
  useEffect(() => {
    const c = ctl.current;
    c?.setSuspended(!active);
    if (!active || !c) return;
    const rect = host.current?.getBoundingClientRect();
    if (rect) c.resize(rect.width, rect.height);
    activate(c);
    // Some WebView2 versions change only devicePixelRatio while idle, without a resize or media event.
    // Check just the active pane, with no layout reads or drawing at a stable scale.
    let timer: number | undefined;
    const checkScale = () => {
      if (c.dpr !== pixelRatio()) c.kick();
    };
    const visibility = () => {
      window.clearInterval(timer);
      if (document.hidden) return;
      checkScale();
      timer = window.setInterval(checkScale, 1000);
    };
    visibility();
    document.addEventListener("visibilitychange", visibility);
    return () => {
      document.removeEventListener("visibilitychange", visibility);
      window.clearInterval(timer);
    };
  }, [active]);
  return (
    <div ref={host} className="sheet-host" data-workspace-zone="" tabIndex={-1} role="tabpanel" aria-label={tab.page === null ? "Alle Blätter" : `Blatt ${tab.page}`} style={active ? undefined : { display: "none" }}>
      <canvas ref={base} />
      <canvas ref={over} className="over" />
    </div>
  );
}

/** Shows a device from a list tab: the sheet tab used last comes to the front (else all sheets), then the device. */
export function showFromList(page: number, sym: number) {
  const id = [...panes].find(([, c]) => c === view.sheet)?.[0] ?? ALL_ID;
  activateSheetTab(id);
  // the pane must be visible and sized before it scrolls
  requestAnimationFrame(() => requestAnimationFrame(() => void showSymbol(page, sym)));
}

// Restore the active tab when the main window regains focus.
export function activateDocked() {
  const c = panes.get(sheetTabs.get().active);
  if (c && view.sheet !== c) activate(c);
}

// Vertical drag distance to detach a tab.
const OUT = 40;
// Horizontal drag threshold.
const SLOP = 4;

// Return the insertion marker and next tab, or null if the position is unchanged.
function dropAt(bar: HTMLElement, id: string, x: number): { before: string | null; x: number } | null {
  const els = [...bar.querySelectorAll<HTMLElement>("[data-sheet-tab]")].filter((el) => el.dataset.sheetTab !== ALL_ID);
  const i = els.findIndex((el) => {
    const r = el.getBoundingClientRect();
    return x < (r.left + r.right) / 2;
  });
  const before = i < 0 ? null : els[i].dataset.sheetTab!;
  const self = els.findIndex((el) => el.dataset.sheetTab === id);
  if (before === id || (self >= 0 && (els[self + 1]?.dataset.sheetTab ?? null) === before)) return null;
  const r = (i < 0 ? els[els.length - 1] : els[i])?.getBoundingClientRect();
  return r ? { before, x: i < 0 ? r.right : r.left } : null;
}

// Reorder within the tab bar or drag outside to detach.
function dragTab(e: React.MouseEvent, tab: SheetTab, bar: HTMLElement) {
  if (tab.id === ALL_ID) return;
  const r = bar.getBoundingClientRect();
  // a list tab stays in the bar
  const outside = (y: number) => !tab.list && (y < r.top - OUT || y > r.bottom + OUT);
  const x0 = e.clientX;
  let moving = false;
  let drop: ReturnType<typeof dropAt> = null;
  const mark = document.createElement("div");
  mark.className = "sheet-tab-mark";
  Object.assign(mark.style, { top: `${r.top}px`, height: `${r.height}px`, display: "none" });
  document.body.append(mark);
  const prev = document.body.style.cursor;
  const move = (m: MouseEvent) => {
    moving ||= Math.abs(m.clientX - x0) > SLOP;
    const out = outside(m.clientY);
    drop = moving && !out ? dropAt(bar, tab.id, m.clientX) : null;
    mark.style.display = drop ? "" : "none";
    if (drop) mark.style.left = `${drop.x - 1}px`;
    document.body.style.cursor = out ? "copy" : prev;
  };
  const up = (u: MouseEvent) => {
    window.removeEventListener("mousemove", move, true);
    window.removeEventListener("mouseup", up, true);
    document.body.style.cursor = prev;
    mark.remove();
    if (outside(u.clientY)) void detachAtCursor(tab.id);
    else if (drop) moveSheetTab(tab.id, drop.before);
  };
  window.addEventListener("mousemove", move, true);
  window.addEventListener("mouseup", up, true);
  e.preventDefault();
}

// Keep the sheet controller mounted while the workspace is empty.
function StartSheet() {
  return (
    <section className="sheet-start" aria-label="Erste Schritte">
      <div>
        <h1>Schema</h1>
        <button type="button" onClick={() => runCommand("file.open")}>
          <FolderOpen size={20} aria-hidden="true" /> Schema öffnen <kbd className="sg-key">Strg+O</kbd>
        </button>
        <button type="button" onClick={() => runCommand("file.new")}>
          <FilePlus size={20} aria-hidden="true" /> Neu erstellen <kbd className="sg-key">Strg+N</kbd>
        </button>
        <button type="button" onClick={() => runCommand("ai.session")}>
          <ChatCenteredText size={20} aria-hidden="true" /> Mit KI planen <kbd className="sg-key">Strg+L</kbd>
        </button>
      </div>
    </section>
  );
}

// Tab bar and attached views.
export function SheetArea({ boot }: { boot: (c: SheetController) => () => void }) {
  const t = useSheetTabs();
  const pages = useUi((s) => s.pages);
  const empty = useUi(s => s.ready && !s.docName && !s.docPath && !s.pages.length);
  const bar = useRef<HTMLDivElement>(null);
  const tabs = docked(t);
  const title = (tab: SheetTab) => {
    if (tab.list) return listTitle(tab.list);
    if (tab.page === null) return "Alle Blätter";
    const p = pages.find((q) => q.num === tab.page);
    return p?.title ? `${tab.page} ${p.title}` : `Blatt ${tab.page}`;
  };
  // Route commands back to this tab when the main window regains focus.
  useEffect(() => {
    let off: (() => void) | undefined;
    let alive = true;
    void getCurrentWindow()
      .onFocusChanged(({ payload }) => payload && activateDocked())
      .then((f) => (alive ? (off = f) : f()))
      .catch(() => undefined);
    window.addEventListener("pointerdown", activateDocked, true);
    window.addEventListener("keydown", activateDocked, true);
    return () => {
      alive = false;
      off?.();
      window.removeEventListener("pointerdown", activateDocked, true);
      window.removeEventListener("keydown", activateDocked, true);
    };
  }, []);
  const menu = (e: React.MouseEvent, tab: SheetTab) => {
    e.preventDefault();
    if (tab.id === ALL_ID) return;
    if (tab.list) return openLocalMenu(title(tab), [{ label: "Schliessen", run: () => closeSheetTab(tab.id) }], { x: e.clientX, y: e.clientY });
    openLocalMenu(
      title(tab),
      [
        { label: "Duplizieren", run: () => duplicateSheetTab(tab.id) },
        { label: "In neuem Fenster", run: () => void detachAtCursor(tab.id) },
        { sep: true, label: "" },
        { label: "Schliessen", run: () => closeSheetTab(tab.id) },
      ],
      { x: e.clientX, y: e.clientY },
    );
  };
  return (
    <main className="sheet-area">
      <div className="sheet-tabs" ref={bar}>
        <HScroll className="dk-tabs-wrap" trackClassName="dk-tabs" role="tablist" label="Blatt-Tabs" onActivate={i => activateSheetTab(tabs[i].id)} cur={`[data-sheet-tab="${CSS.escape(t.active)}"]`} watch={tabs.map((x) => x.id).join(",")}>
          {tabs.map((tab) => (
            <div
              key={tab.id}
              data-sheet-tab={tab.id}
              role="tab"
              aria-selected={tab.id === t.active}
              tabIndex={tab.id === t.active ? 0 : -1}
              className={`dk-tab sheet-tab${tab.id === t.active ? " is-active" : ""}`}
              title={isAll(tab) ? "Alle Blätter untereinander" : tab.list ? `${title(tab)} als Tabelle (Mittelklick oder Strg+W schliesst)` : `${title(tab)} (Mittelklick oder Strg+W schliesst, aus der Leiste ziehen löst)`}
              onMouseDown={(e) => {
                if (e.button !== 0) return;
                activateSheetTab(tab.id);
                if (bar.current) dragTab(e, tab, bar.current);
              }}
              onAuxClick={(e) => e.button === 1 && tab.id !== ALL_ID && closeSheetTab(tab.id)}
              onContextMenu={(e) => menu(e, tab)}
            >
              <span className="label">{title(tab)}</span>
              {tab.id !== ALL_ID && (
                <button
                  type="button"
                  className="sheet-tab-x"
                  aria-label={`${title(tab)} schliessen`}
                  onMouseDown={(e) => e.stopPropagation()}
                  onClick={() => closeSheetTab(tab.id)}
                >
                  <X size={10} weight="bold" />
                </button>
              )}
            </div>
          ))}
        </HScroll>
      </div>
      <div className="sheet-panes">
        {tabs.map((tab) =>
          tab.list ? (
            <ListGrid key={tab.id} list={tab.list} active={tab.id === t.active} show={showFromList} />
          ) : (
            <SheetPane key={tab.id} tab={tab} active={tab.id === t.active} boot={tab.id === ALL_ID ? boot : undefined} />
          ),
        )}
        {empty && t.active === ALL_ID && <StartSheet />}
      </div>
    </main>
  );
}
