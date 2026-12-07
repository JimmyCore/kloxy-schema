// Blattfläche mit Tabs (docs/tabs-plan.md): oben die Tab-Leiste, darunter je Tab eine eigene Blattansicht. Der erste Tab
// zeigt alle Blätter, jeder weitere ein Blatt. Sichtbar ist nur der aktive Tab; er ist `view.sheet`, auf ihn beziehen
// sich Befehle. Was für alle gilt (geänderte Blätter, Blattliste, Auswahl, Vorlage), geht an `view.all`.

import { X } from "@phosphor-icons/react";
import { useEffect, useRef } from "react";
import { applyGoto } from "../commands/edit";
import { execKernel, runCommand } from "../commands/registry";
import { applyToSheet } from "../commands/settings";
import { applySheetTheme } from "../commands/sheetTheme";
import { refreshProject } from "../project/sync";
import { SheetController } from "../sheet";
import { openFieldEditor } from "../sheet/fieldEditor";
import { ALL_ID, type SheetTab } from "../sheet/tabs";
import { applyFlags, refreshSheets, store, useUi, view, workspaceOf } from "../state";
import { openContextMenu } from "./ContextMenu";
import { HScroll } from "./HScroll";
import { syncPage } from "./panels/projectUi";
import { activateSheetTab, closeSheetTab, retargetSheetTab, useSheetTabs } from "./sheetTabs";

/** Rückrufe einer Ansicht an die Oberfläche. Was den Zustand der Oberfläche setzt, gilt nur für die aktive Ansicht. */
function wireSheet(c: SheetController, tabId: string) {
  const active = () => view.sheet === c;
  c.onChange = () => active() && store.set({ zoom: c.zoom });
  c.onPointer = (p) => active() && store.set({ pointer: p });
  c.onCommitted = refreshProject;
  c.onRefreshed = (changed, gen) => refreshSheets(changed, gen, c);
  c.onOnly = (num) => retargetSheetTab(tabId, num);
  c.onAskText = () => store.set({ dialog: "text-new" });
  c.onOpenCommand = (id) => runCommand(id);
  c.onEditField = (f, page) =>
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
  c.onEditText = (idx, text) => store.set({ dialog: "text-edit", editText: { idx, text } });
  c.onGoto = applyGoto;
  // das Blatt, auf dem rechts geklickt wurde, ist ab jetzt das aktuelle (Befehle ohne Auswahl wirken dort); in «Alle
  // Blätter» lässt es sich auch in einem eigenen Tab öffnen
  c.onContext = (m, at) => {
    store.set({ page: m.page });
    const tab = c.only === null && m.page > 0 ? [{ kind: "sep" as const, label: "", cmd: "", arg: null, keys: "", enabled: false, items: [], prompt: null }, { kind: "item" as const, label: "In neuem Tab öffnen", cmd: "ui.tab", arg: String(m.page), keys: "", enabled: true, items: [], prompt: null }] : [];
    openContextMenu({ ...m, items: [...m.items, ...tab] }, at);
  };
  c.onNavButton = (back) => runCommand(back ? "nav.back" : "nav.forward");
  // die Auswahl gibt es einmal (Kern): auch die anderen Tabs zeigen sie
  c.onSelection = (n, page) => {
    store.set({ selection: n, selectionPage: page });
    for (const o of view.all) if (o !== c) o.setSelection([...c.selection], page);
  };
  c.onKernel = (message, flags) => {
    if (message) store.set({ message });
    if (flags) {
      applyFlags(flags);
      for (const o of view.all) {
        if (o.tool !== flags.tool) {
          // Spurpunkte, Hilfslinien, Feldabgang und Anschlussmarken gehören zum alten Werkzeug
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
    const s = store.get();
    const kind = s.pages.find((p) => p.num === num)?.kind ?? "";
    const ws = workspaceOf(kind);
    store.set(s.autoWorkspace && ws && ws !== s.workspace ? { page: num, workspace: ws } : { page: num });
  };
}

/** Eine Ansicht wird aktiv: Befehle wirken dort, Statusleiste und Kern folgen ihrem Blatt. */
function activate(c: SheetController) {
  view.sheet = c;
  c.onPage(c.currentPage());
  store.set({ zoom: c.zoom });
  void syncPage();
  c.dirty = true;
  c.overDirty = true;
  c.kick();
}

/** Ansicht eines Tabs. `boot`: einmal nach dem Anlegen (Start des Programms, nur «Alle Blätter»). */
function SheetPane({ tab, active, boot }: { tab: SheetTab; active: boolean; boot?: (c: SheetController) => () => void }) {
  const host = useRef<HTMLDivElement>(null);
  const base = useRef<HTMLCanvasElement>(null);
  const over = useRef<HTMLCanvasElement>(null);
  const ctl = useRef<SheetController | null>(null);
  useEffect(() => {
    const c = new SheetController(base.current!, over.current!);
    ctl.current = c;
    c.only = tab.page;
    view.all.push(c);
    wireSheet(c, tab.id);
    applySheetTheme();
    applyToSheet();
    c.setShowGrid(store.get().showGrid);
    c.setPages(store.get().pages);
    if (tab.page !== null) c.fitPage();
    const ro = new ResizeObserver(() => {
      const r = host.current!.getBoundingClientRect();
      c.resize(r.width, r.height);
    });
    ro.observe(host.current!);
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
      stop?.();
      unsub();
      ro.disconnect();
      view.all = view.all.filter((o) => o !== c);
      if (view.sheet === c) view.sheet = null;
      ctl.current = null;
    };
  }, []);
  // der Tab zeigt ein anderes Blatt (gemerkte Tabs eines anderen Projekts mit derselben Kennung)
  useEffect(() => {
    const c = ctl.current;
    if (c && c.only !== tab.page) c.showOnly(tab.page);
  }, [tab.page]);
  useEffect(() => {
    if (active && ctl.current) activate(ctl.current);
  }, [active]);
  return (
    <div ref={host} className="sheet-host" role="tabpanel" aria-label={tab.page === null ? "Alle Blätter" : `Blatt ${tab.page}`} style={active ? undefined : { display: "none" }}>
      <canvas ref={base} />
      <canvas ref={over} className="over" />
    </div>
  );
}

/** Die Blattfläche: Tab-Leiste und die Ansichten der Tabs. */
export function SheetArea({ boot }: { boot: (c: SheetController) => () => void }) {
  const t = useSheetTabs();
  const pages = useUi((s) => s.pages);
  const title = (tab: SheetTab) => {
    if (tab.page === null) return "Alle Blätter";
    const p = pages.find((q) => q.num === tab.page);
    return p?.title ? `${tab.page} ${p.title}` : `Blatt ${tab.page}`;
  };
  return (
    <main className="sheet-area">
      <div className="sheet-tabs">
        <HScroll className="dk-tabs-wrap" trackClassName="dk-tabs" role="tablist" label="Blatt-Tabs" cur={`[data-sheet-tab="${CSS.escape(t.active)}"]`} watch={t.tabs.map((x) => x.id).join(",")}>
          {t.tabs.map((tab) => (
            <div
              key={tab.id}
              data-sheet-tab={tab.id}
              role="tab"
              aria-selected={tab.id === t.active}
              tabIndex={tab.id === t.active ? 0 : -1}
              className={`dk-tab sheet-tab${tab.id === t.active ? " is-active" : ""}`}
              title={tab.page === null ? "Alle Blätter untereinander" : `${title(tab)} (Mittelklick oder Strg+W schliesst)`}
              onMouseDown={(e) => e.button === 0 && activateSheetTab(tab.id)}
              onAuxClick={(e) => e.button === 1 && tab.id !== ALL_ID && closeSheetTab(tab.id)}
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
        {t.tabs.map((tab) => (
          <SheetPane key={tab.id} tab={tab} active={tab.id === t.active} boot={tab.id === ALL_ID ? boot : undefined} />
        ))}
      </div>
    </main>
  );
}
