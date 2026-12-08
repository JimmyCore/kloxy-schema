// Gelöster Blatt-Tab (docs/tabs-plan.md, T2), Seite des Fensters `blatt-…`: eine eigene Blattansicht, voll bearbeitbar.
// Zeiger und Blattbilder gehen direkt an den Kern (er ist für alle Fenster derselbe). Zustand der Oberfläche, Befehle
// und Dialoge gehören dem Hauptfenster (dock/bridge.ts); die Rückrufe der Ansicht laufen dort durch dieselbe
// Verdrahtung wie die Tabs der Leiste (shell/sheetWindows.ts). Kontextmenü und Feldeingabe bleiben im Fenster.

import { ArrowSquareIn } from "@phosphor-icons/react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { bindKernel, runCommand } from "../commands/registry";
import { applyToSheet, loadSettings } from "../commands/settings";
import { applySheetTheme } from "../commands/sheetTheme";
import { onSettingsBroadcast, remote, startPanelBridge } from "../dock/bridge";
import { reportGeometryLater, WINDOW_LABEL } from "../dock/win";
import { core } from "../ipc";
import type { SheetController } from "../sheet";
import type { SheetTab } from "../sheet/tabs";
import { store, useUi, view } from "../state";
import { ContextMenuHost, openContextMenu } from "./ContextMenu";
import { sheetKey } from "./keys";
import { fieldEditor, SheetPane } from "./SheetArea";
import type { SheetMirror, SheetMsg, SheetWinInfo } from "./sheetWindows";
import { unpack } from "./sheetWire";

/** Rückrufe, die im Fenster bleiben (Pop-up und Eingabe über der eigenen Ansicht). */
const LOCAL = new Set(["onContext", "onEditField"]);
/** Rückrufe im Takt der Maus: höchstens einer je Bild geht ans Hauptfenster. */
const PER_FRAME = new Set(["onPointer", "onChange"]);

const mirrorOf = (c: SheetController): SheetMirror => ({ zoom: c.zoom, selection: [...c.selection], page: c.currentPage(), tool: c.tool });

/** Rückrufe der Ansicht ans Hauptfenster (Anfrage `sheetCb`), mit dem Stand der Ansicht. `follow`: das Fenster springt
 *  auf ein anderes Blatt (Titel). */
function wireWindow(c: SheetController, follow: (page: number) => void) {
  const cb = c as unknown as Record<string, unknown>;
  for (const k of Object.keys(cb)) {
    if (!/^on[A-Z]/.test(k) || LOCAL.has(k)) continue;
    const send = (args: unknown[]) => void remote?.call("sheetCb", WINDOW_LABEL, k, args, mirrorOf(c)).catch(() => undefined);
    if (PER_FRAME.has(k)) {
      let last: unknown[] | null = null;
      cb[k] = (...args: unknown[]) => {
        if (!last) requestAnimationFrame(() => (send(last!), (last = null)));
        last = args;
      };
    } else cb[k] = (...args: unknown[]) => send(args);
  }
  c.onContext = (m, at) => {
    store.set({ page: m.page });
    openContextMenu(m, at);
  };
  c.onEditField = fieldEditor(c);
  const toMain = c.onOnly;
  c.onOnly = (num) => {
    toMain(num);
    follow(num);
  };
}

/** Aufruf oder Feld vom Stellvertreter im Hauptfenster an die eigene Ansicht. */
function apply(m: SheetMsg) {
  const c = view.sheet as unknown as Record<string, unknown> | null;
  if (!c) return;
  if ("call" in m) {
    const f = c[m.call];
    if (typeof f === "function") (f as (...a: unknown[]) => unknown).apply(c, Array.isArray(m.args) ? m.args : []);
  } else if (!/^on[A-Z]/.test(m.set)) c[m.set] = m.value;
}

/** Dieses Fenster wird bedient: Befehle des Hauptfensters wirken ab jetzt hier (vor dem Befehl der Taste abgeschickt). */
const markActive = () => void remote?.call("sheetActive", WINDOW_LABEL).catch(() => undefined);

/** Tasten: wie im Hauptfenster; die Tab-Befehle meinen hier dieses Fenster. */
function run(id: string) {
  if (id === "tab.close") void remote?.call("sheetClose", WINDOW_LABEL).catch(() => undefined);
  else if (!id.startsWith("tab.")) runCommand(id);
}

export function SheetWindow() {
  const [tab, setTab] = useState<SheetTab | null>(null);
  const pages = useUi((s) => s.pages);
  const page = tab && pages.some((p) => p.num === tab.page) ? tab.page : null;
  const info = pages.find((p) => p.num === page);
  const title = info?.title ? `${page} ${info.title}` : page != null ? `Blatt ${page}` : "";
  useEffect(() => {
    if (title) document.title = `kloxy.ai / ${title}`;
  }, [title]);
  useEffect(() => {
    let alive = true;
    const offs: (() => void)[] = [];
    const report = reportGeometryLater();
    offs.push(
      onSettingsBroadcast(
        () =>
          void loadSettings().then(() => {
            applyToSheet();
            applySheetTheme();
          }),
      ),
    );
    void (async () => {
      offs.push(await listen("ui-sheet", (e) => apply(unpack<SheetMsg>(e.payload)), { target: WINDOW_LABEL }));
      await startPanelBridge();
      bindKernel(await core.implemented().catch(() => [] as string[]));
      await loadSettings();
      const t = await remote?.call<SheetWinInfo | null>("sheetWin", WINDOW_LABEL).catch(() => null);
      if (!alive) return;
      if (t) setTab({ id: t.tab, page: t.page });
      const w = getCurrentWindow();
      offs.push(await w.onMoved(report).catch(() => () => undefined));
      offs.push(await w.onResized(report).catch(() => () => undefined));
      report();
      // Prüfstand (--page): Zustand per DevTools-Protokoll lesbar wie im Hauptfenster
      if ((await core.startPage().catch(() => null)) != null) (window as unknown as { __sg: unknown }).__sg = { store, view, runCommand, label: WINDOW_LABEL };
    })();
    const onKey = (e: KeyboardEvent) => {
      markActive();
      sheetKey(e, { run });
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("pointerdown", markActive, true);
    return () => {
      alive = false;
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("pointerdown", markActive, true);
      report.cancel();
      offs.forEach((f) => f());
    };
  }, []);
  return (
    <div className="sg dk-float sheet-window">
      <div className="sheet-tabs">
        <div className="dk-tab sheet-tab is-active" role="heading" aria-level={1}>
          <span className="label">{title}</span>
        </div>
        <span style={{ flex: 1 }} />
        <button type="button" className="sg-btn" title="Zurück als Tab ins Hauptfenster" onClick={() => void remote?.call("sheetAttach", WINDOW_LABEL).catch(() => undefined)}>
          <ArrowSquareIn size={15} />
          Andocken
        </button>
      </div>
      <div className="sheet-panes">{tab && <SheetPane key={tab.id} tab={tab} active wire={(c) => wireWindow(c, (page) => setTab((t) => t && { ...t, page }))} />}</div>
      <ContextMenuHost />
    </div>
  );
}
