// kloxy.ai Desktop: Gerüst aus UX-Schritt 3–6 (Variante B „Ablauf“ mit Kopf K1, Look Leitwarte).
// Titelleiste · Reiterzeile mit Arbeitsbereich · Menüband · Mitte Blatt · links, rechts und unten frei steckbare Reiter (dock/) ·
// unten Befehlszeile · Statusleiste. Reiter lassen sich auch als eigene Fenster lösen (dock/PanelWindow.tsx).

import { useEffect, useRef } from "react";
import { runBench } from "./bench";
import { bindKernel, execKernel, runCommand } from "./commands/registry";
import { applyGoto, nudge } from "./commands/edit";
import { showWorkspace } from "./commands/open";
import { startAiSync } from "./ai/sync";
import { startFollowSync } from "./shell/panels/projectUi";
import { refreshProject } from "./project/sync";
import { core } from "./ipc";
import { focusCommandLine } from "./shell/CommandLine";
import { StatusBar } from "./shell/Panels";
import { DockBottom, DockSide } from "./dock/DockArea";
import { DockDragLayer } from "./dock/drag";
import { startDockHost } from "./dock/host";
import { sideHasTabs } from "./dock/model";
import { dock, useDock } from "./dock/store";
import * as dockActions from "./dock/actions";
import { startDockWindows } from "./dock/windows";
import { ExpandHandles } from "./shell/ExpandHandles";
import { Ribbon } from "./shell/Ribbon";
import { AccessDialog } from "./shell/AccessDialog";
import { PageDialogs } from "./shell/PageDialogs";
import { PanelHost } from "./shell/panels/PanelHost";
import { SymbolPicker } from "./shell/SymbolPicker";
import { TitleBar } from "./shell/TitleBar";
import { SHEET_THEMES, SheetController } from "./sheet";
import { applyToSheet, loadSettings } from "./commands/settings";
import { applySheetTheme } from "./commands/sheetTheme";
import { ContextMenuHost, openContextMenu } from "./shell/ContextMenu";
import { QuickInsertHost } from "./shell/QuickInsert";
import { applyFlags, store, useUi, view, workspaceOf } from "./state";
import { openFieldEditor } from "./sheet/fieldEditor";
import { speak } from "./ai/speech";

/** Tastenkürzel → Befehl. Buchstaben ohne Strg gehen in die Befehlszeile (AutoCAD). Gelöste Fenster nutzen dieselben Kürzel. */
export const KEYS: Record<string, string> = {
  "Ctrl+F1": "view.ribbon",
  "Ctrl+B": "view.left",
  "Ctrl+Shift+B": "view.right",
  "Ctrl+Shift+J": "view.bottom",
  F12: "view.focus",
  "Ctrl+,": "app.settings",
  F1: "app.keys",
  "Ctrl+1": "ws.prinzip",
  "Ctrl+2": "ws.elektro",
  "Ctrl+3": "ws.sps",
  "Ctrl+0": "view.fit",
  "Ctrl++": "view.zoomin",
  "Ctrl+=": "view.zoomin",
  "Ctrl+-": "view.zoomout",
  "Ctrl+S": "file.save",
  "Ctrl+Shift+S": "file.saveas",
  "Ctrl+O": "file.open",
  "Ctrl+N": "file.new",
  "Ctrl+P": "file.print",
  "Ctrl+E": "file.pdf",
  "Ctrl+A": "edit.selectall",
  "Ctrl+Z": "edit.undo",
  "Ctrl+Y": "edit.redo",
  "Ctrl+D": "mod.copy",
  "Ctrl+C": "edit.copy",
  "Ctrl+X": "edit.cut",
  "Ctrl+V": "edit.paste",
  "Ctrl+Shift+V": "edit.paste.orig",
  "Ctrl+F": "edit.find",
  "Ctrl+Shift+P": "check.connections",
  "Ctrl+Shift+F9": "dev.perf",
  F2: "edit.rename",
  "Ctrl+J": "xlink.follow",
  "Alt+ArrowLeft": "nav.back",
  "Alt+ArrowRight": "nav.forward",
  Home: "sheet.first",
  End: "sheet.last",
  "Ctrl+Shift+D": "mod.array",
  "Ctrl+R": "mod.rotate",
  "Ctrl+L": "ai.session",
  "Ctrl+Shift+L": "mod.protect",
  "Ctrl+Shift+W": "auto.page",
  PageDown: "sheet.next",
  PageUp: "sheet.prev",
  Insert: "tool.symbol",
  Delete: "mod.delete",
  F7: "view.grid",
  F9: "view.snap",
  F11: "view.track",
};

/** Elemente, die ihre Tasten selbst brauchen: der globale Handler lässt Pfeile, Enter, Leertaste und Buchstaben dort in Ruhe. */
const WIDGETS = 'button, select, a[href], summary, [role="button"], [role="tree"], [role="treeitem"], [role="listbox"], [role="option"], [role="menu"], [role="menuitem"], [role="tab"], [role="tablist"]';

export function keyName(e: KeyboardEvent): string {
  const k = e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return (e.altKey && !e.ctrlKey ? "Alt+" : "") + (e.ctrlKey ? "Ctrl+" : "") + (e.shiftKey && (e.key.length > 1 || (e.ctrlKey && /^[a-z]$/i.test(e.key))) ? "Shift+" : "") + k;
}

function SheetView() {
  const host = useRef<HTMLDivElement>(null);
  const base = useRef<HTMLCanvasElement>(null);
  const over = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = new SheetController(base.current!, over.current!);
    view.sheet = c;
    applySheetTheme();
    c.onChange = () => store.set({ zoom: c.zoom });
    c.onPointer = (p) => store.set({ pointer: p });
    c.onCommitted = refreshProject;
    c.onAskText = () => store.set({ dialog: "text-new" });
    c.onOpenCommand = (id) => runCommand(id);
    c.onEditField = (f, page) => openFieldEditor(c, f, page, async (arg) => {
      const r = await execKernel("form.field", arg);
      return { ok: r.ok, message: r.message };
    }, (cmd) => runCommand(cmd));
    c.onEditText = (idx, text) => store.set({ dialog: "text-edit", editText: { idx, text } });
    c.onGoto = applyGoto;
    // das Blatt, auf dem rechts geklickt wurde, ist ab jetzt das aktuelle (Befehle ohne Auswahl wirken dort)
    c.onContext = (m, at) => {
      store.set({ page: m.page });
      openContextMenu(m, at);
    };
    c.onNavButton = (back) => runCommand(back ? "nav.back" : "nav.forward");
    applyToSheet();
    c.onSelection = (n, page) => store.set({ selection: n, selectionPage: page });
    c.onKernel = (message, flags) => {
      if (message) store.set({ message });
      if (flags) {
        applyFlags(flags);
        if (c.tool !== flags.tool) {
          // Spurpunkte, Hilfslinien, Feldabgang und Anschlussmarken gehören zum alten Werkzeug
          c.acquired = [];
          c.guides = [];
          c.feederPlan = null;
          c.hoverMarks = [];
        }
        c.tool = flags.tool;
        if (flags.tool !== "place" && flags.tool !== "feeder" && flags.tool !== "terminal" && flags.tool !== "typical") c.setGhost(null);
        c.setBaseCursor(flags.tool === "select" ? "default" : "crosshair");
      }
    };
    c.onPage = (num) => {
      const s = store.get();
      const kind = s.pages.find((p) => p.num === num)?.kind ?? "";
      const ws = workspaceOf(kind);
      store.set(s.autoWorkspace && ws && ws !== s.workspace ? { page: num, workspace: ws } : { page: num });
    };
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
    let alive = true;
    (async () => {
      const bench = await core.benchMode();
      const w = await core.workspace();
      if (!alive) return;
      bindKernel(await core.implemented());
      await loadSettings();
      if (bench) c.autoLoad = false;
      showWorkspace(w);
      store.set({ ready: true });
      void startAiSync();
      void startFollowSync();
      // gelöste Fenster der letzten Sitzung wieder öffnen (Lage gemerkt) und dem Layout folgen; erst wenn das Hauptfenster
      // ihre Anmeldung hört. Im Messlauf (--bench) nicht: dort zählt nur das Hauptfenster.
      if (!bench) void startDockHost().then(startDockWindows);
      const start = await core.startPage();
      if (start != null) {
        c.scrollToPage(start, false);
        // Diagnosezugang nur in Prüfstand-Läufen (--page): DevTools-Protokoll kann Zustand lesen und Auswahl auslösen
        (window as unknown as { __sg: unknown }).__sg = { view, store, runCommand, execKernel, themes: SHEET_THEMES, dock, dockActions, speak };
      }
      if (bench) {
        try {
          await runBench(c, w);
        } catch (e) {
          await core.benchLog(`Abbruch: ${e instanceof Error ? e.stack ?? e.message : String(e)}`);
          await core.benchDone(JSON.stringify({ error: String(e) }));
        }
      }
    })();
    return () => {
      alive = false;
      unsub();
      ro.disconnect();
      view.sheet = null;
    };
  }, []);
  return (
    <main ref={host} className="sheet-host">
      <canvas ref={base} />
      <canvas ref={over} className="over" />
    </main>
  );
}

export function App() {
  const ribbonOpen = useUi((s) => s.ribbonOpen);
  const ws = useUi((s) => s.workspace);
  const leftOpen = useUi((s) => s.leftOpen);
  const rightOpen = useUi((s) => s.rightOpen);
  const bottomOpen = useUi((s) => s.bottomOpen);
  const size = useDock((s) => s.size);
  const hasLeft = useDock((s) => sideHasTabs(s, "left"));
  const hasRight = useDock((s) => sideHasTabs(s, "right"));
  const hasBottom = useDock((s) => sideHasTabs(s, "bottom"));
  useEffect(() => {
    void startDockHost();
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // Ereignisse ohne Element als Ziel (Fenster, Dokument) zaehlen wie die Seite selbst
      const t = e.target instanceof Element ? (e.target as HTMLElement) : null;
      if (t?.closest?.("input, textarea, [contenteditable]")) return;
      // Bedienelemente behalten ihre Tasten (Pfeile im Gerätebaum, Enter und Leertaste auf einem Knopf, Auswahllisten);
      // nur Kürzel mit Strg, Alt oder Funktionstaste laufen weiter, sonst ginge Strg+Z nach jedem Klick auf einen Knopf verloren
      const chord = e.ctrlKey || e.altKey || e.metaKey || /^F\d{1,2}$/.test(e.key);
      if (t?.closest?.(WIDGETS)) {
        if (!chord) return;
      } else if (!chord && t && t !== document.body && t !== document.documentElement && !t.closest(".sheet-host")) {
        // sonst nur bei Fokus auf Seite, Blattbereich oder Leinwand
        return;
      }
      // open dialogs and panels keep their keys (Enter, Delete, Ctrl+Z ... must not reach the document behind them)
      if (t?.closest?.('[role="dialog"], [role="menu"]') || store.get().dialog || store.get().panel) return;
      const name = keyName(e);
      if (name === "Ctrl+K") {
        e.preventDefault();
        focusCommandLine();
        return;
      }
      const id = KEYS[name];
      if (id) {
        e.preventDefault();
        runCommand(id);
        return;
      }
      // Pfeiltasten verschieben die Auswahl um einen Rasterschritt, mit Umschalt um fünf
      if (e.key.startsWith("Arrow") && !e.ctrlKey && !e.altKey && !e.metaKey && store.get().tool === "select" && store.get().selection > 0) {
        e.preventDefault();
        const n = e.shiftKey ? 5 : 1;
        void nudge(e.key === "ArrowLeft" ? -n : e.key === "ArrowRight" ? n : 0, e.key === "ArrowUp" ? n : e.key === "ArrowDown" ? -n : 0);
        return;
      }
      if (e.key === "Escape") {
        view.sheet?.cancel();
        if (store.get().tool !== "select") runCommand("tool.select");
        store.set({ message: "*Abbruch*" });
        return;
      }
      // Symbol-Werkzeug: R dreht das schwebende Symbol, Umschalt+R spiegelt
      if (store.get().tool === "place" && !e.ctrlKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "r") {
        e.preventDefault();
        runCommand(e.shiftKey ? "tool.place.mirror" : "tool.place.rotate");
        return;
      }
      // Tab: nächste Variante der Familie (Schütz -10 → -11), Umschalt+Tab die vorige
      if (store.get().tool === "place" && e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.metaKey) {
        e.preventDefault();
        runCommand(e.shiftKey ? "tool.place.variant.back" : "tool.place.variant");
        return;
      }
      if (e.key === "Tab" && store.get().tool === "line") {
        e.preventDefault();
        view.sheet?.flip();
        return;
      }
      // Autoconnect: Enter zieht die vorgeschlagenen Leitungen
      if (e.key === "Enter" && view.sheet?.autoLinks.length) {
        e.preventDefault();
        runCommand("auto.accept");
        return;
      }
      if (store.get().tool === "line") {
        // Länge tippen: Ziffern, Komma oder Punkt, Rückschritt; Enter zeichnet oder beendet
        if (/^\d$/.test(e.key) || e.key === "." || e.key === "," || e.key === "Backspace") {
          e.preventDefault();
          view.sheet?.digit(e.key === "Backspace" ? 11 : e.key === "." || e.key === "," ? 10 : parseInt(e.key, 10));
          return;
        }
        if (e.key === "Enter") {
          e.preventDefault();
          view.sheet?.finish();
          return;
        }
      }
      if (store.get().tool === "array" && /^\d$/.test(e.key)) {
        e.preventDefault();
        view.sheet?.digit(parseInt(e.key, 10));
        return;
      }
      if (e.key === "Enter" && (store.get().tool === "shape" || store.get().tool === "array")) {
        e.preventDefault();
        view.sheet?.finish();
        return;
      }
      // Enter oder Leertaste wiederholt den letzten Befehl (AutoCAD)
      if ((e.key === "Enter" || e.key === " ") && store.get().lastCommand) {
        e.preventDefault();
        runCommand(store.get().lastCommand!);
        return;
      }
      // Tippen ohne Strg startet die Befehlszeile (wie AutoCAD)
      if (!e.ctrlKey && !e.altKey && !e.metaKey && e.key.length === 1 && /[\p{L}\d]/u.test(e.key)) {
        e.preventDefault();
        focusCommandLine(e.key);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  // Breiten und Höhe aus dem Layout (am Rand gezogen, gemerkt); ohne gemerkte Höhe gilt die Vorgabe des Arbeitsbereichs
  const bottomPart = size.bottom != null ? `${size.bottom}px` : ws === "sps" ? "var(--h-bottom-io)" : "var(--h-bottom)";
  const bottomH = bottomOpen && hasBottom ? `calc(var(--h-command) + ${bottomPart})` : "var(--h-command)";
  const cols = `${leftOpen && hasLeft ? `${size.left}px` : "0px"} minmax(0, 1fr) ${rightOpen && hasRight ? `${size.right}px` : "0px"}`;
  return (
    <div className="sg app" style={{ gridTemplateRows: `var(--h-title) var(--h-rtabs) ${ribbonOpen ? "var(--h-ribbon)" : "0px"} minmax(0, 1fr) var(--h-status)` }}>
      <TitleBar onSearch={() => focusCommandLine()} />
      <Ribbon />
      {!ribbonOpen && <div />}
      <div className="workspace" style={{ gridTemplateRows: `minmax(0, 1fr) ${bottomH}`, gridTemplateColumns: cols }}>
        <DockSide side="left" />
        <SheetView />
        <DockSide side="right" />
        <DockBottom />
        <ExpandHandles />
      </div>
      <StatusBar />
      <SymbolPicker />
      <AccessDialog />
      <PageDialogs />
      <PanelHost />
      <ContextMenuHost />
      <QuickInsertHost />
      <DockDragLayer />
    </div>
  );
}
