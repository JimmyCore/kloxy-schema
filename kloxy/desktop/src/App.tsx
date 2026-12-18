import { FunctionMarkers } from "./project/panels/FunctionPanel";
// kloxy.ai Desktop: Gerüst aus UX-Schritt 3–6 (Variante B „Ablauf“ mit Kopf K1, Look Leitwarte).
// Titelleiste · Reiterzeile mit Arbeitsbereich · Menüband · Mitte Blatt · links, rechts und unten frei steckbare Reiter (dock/) ·
// unten Befehlszeile · Statusleiste. Reiter lassen sich auch als eigene Fenster lösen (dock/PanelWindow.tsx).

import { useEffect } from "react";
import { runBench } from "./bench";
import { bindKernel, execKernel, runCommand } from "./commands/registry";
import { showWorkspace } from "./commands/open";
import { startAiSync } from "./ai/sync";
import { startFollowSync, startWrittenSync } from "./project/projectUi";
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
import { AccessDialog } from "./ai/AccessDialog";
import { PageDialogs } from "./project/PageDialogs";
import { PanelHost } from "./shell/panels/PanelHost";
import { SymbolPicker } from "./symbols/SymbolPicker";
import { TitleBar } from "./shell/TitleBar";
import { SHEET_THEMES, SheetController } from "./sheet";
import { loadSettings } from "./commands/settings";
import { ContextMenuHost } from "./shell/ContextMenu";
import { QuickInsertHost } from "./symbols/QuickInsert";
import { store, useUi, view } from "./state";
import { SheetArea } from "./shell/SheetArea";
import { sheetKey } from "./shell/keys";
import { startSheetTabs } from "./shell/sheetTabs";
import { startOwnLists } from "./lists/ownLists";
import { startSheetWindows } from "./shell/sheetWindows";
import { speak } from "./ai/speech";
import { SignInDialog } from "./users/SignInDialog";
import { startSignIn } from "./users/session";

/**
 * Start des Programms mit der Ansicht «Alle Blätter»: Schema aus dem Kern holen, Einstellungen, KI- und Nachlauf-Abgleich,
 * gelöste Fenster, Prüfstand. Gibt zurück, was beim Abbau zu beenden ist.
 */
function boot(c: SheetController): () => void {
  let alive = true;
  (async () => {
    const bench = await core.benchMode();
    const w = await core.workspace();
    if (!alive) return;
    bindKernel(await core.implemented());
    await loadSettings();
    await startSignIn();
    if (bench) c.autoLoad = false;
    startSheetTabs();
    startOwnLists();
    showWorkspace(w);
    store.set({ ready: true });
    void startAiSync();
    void startFollowSync();
    void startWrittenSync();
    // gelöste Fenster und Blatt-Tabs der letzten Sitzung wieder öffnen (Lage gemerkt) und dem Layout folgen; erst wenn das Hauptfenster
    // ihre Anmeldung hört. Im Messlauf (--bench) nicht: dort zählt nur das Hauptfenster.
    if (!bench)
      void startDockHost()
        .then(startDockWindows)
        .then(startSheetWindows);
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
  };
}

export function App() {
  const ribbonOpen = useUi((s) => s.ribbonOpen);
  const leftOpen = useUi((s) => s.leftOpen);
  const rightOpen = useUi((s) => s.rightOpen);
  const bottomOpen = useUi((s) => s.bottomOpen);
  const size = useDock((s) => s.size);
  const hasRight = useDock((s) => sideHasTabs(s, "right"));
  const hasBottom = useDock((s) => sideHasTabs(s, "bottom"));
  useEffect(() => {
    void startDockHost();
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => sheetKey(e, { commandLine: focusCommandLine });
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const bottomPart = size.bottom != null ? `${size.bottom}px` : "var(--h-bottom)";
  const bottomH = bottomOpen && hasBottom ? `calc(var(--h-command) + ${bottomPart})` : "var(--h-command)";
  const cols = `${leftOpen ? `${size.left}px` : "0px"} minmax(0, 1fr) ${rightOpen && hasRight ? `${size.right}px` : "0px"}`;
  return (
    <div className="sg app" style={{ gridTemplateRows: `var(--h-title) var(--h-rtabs) ${ribbonOpen ? "var(--h-ribbon)" : "0px"} minmax(0, 1fr) var(--h-status)` }}>
      <TitleBar onSearch={() => focusCommandLine()} />
      <Ribbon />
      {!ribbonOpen && <div />}
      <div className="workspace" style={{ gridTemplateRows: `minmax(0, 1fr) ${bottomH}`, gridTemplateColumns: cols }}>
        <DockSide side="left" />
        <SheetArea boot={boot} />
        <DockSide side="right" />
        <DockBottom />
        <ExpandHandles />
      </div>
      <StatusBar />
      <SymbolPicker />
      <AccessDialog />
      <PageDialogs />
      <FunctionMarkers />
      <PanelHost />
      <SignInDialog />
      <ContextMenuHost />
      <QuickInsertHost />
      <DockDragLayer />
    </div>
  );
}
