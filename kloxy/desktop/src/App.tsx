import { FunctionMarkers } from "./project/panels/FunctionPanel";
// Desktop shell, docked tools and workspace startup.

import { useEffect, useState } from "react";
import { runBench } from "./bench";
import { bindKernel, execKernel, runCommand } from "./commands/registry";
import { showWorkspace } from "./commands/open";
import { startAiSync } from "./ai/sync";
import { startFollowSync, startWrittenSync } from "./project/projectUi";
import { core } from "./ipc";
import { CommandSearch } from "./shell/CommandSearch";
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

/** Initialise the main sheet and return the shutdown callback. */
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
    // Restore detached windows once the host is listening. Benchmarks only use the main window.
    if (!bench)
      void startDockHost()
        .then(startDockWindows)
        .then(startSheetWindows);
    const start = await core.startPage();
    if (start != null) {
      c.scrollToPage(start, false);
      // Expose test controls only when a start page was explicitly requested.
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
  const [search, setSearch] = useState(false);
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
    const onKey = (e: KeyboardEvent) => sheetKey(e, { commandLine: focusCommandLine, search: () => setSearch(true) });
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const bottomPart = size.bottom != null ? `${size.bottom}px` : "var(--h-bottom)";
  const bottomH = bottomOpen && hasBottom ? `calc(var(--h-command) + ${bottomPart})` : "var(--h-command)";
  const cols = `${leftOpen ? `${size.left}px` : "0px"} minmax(0, 1fr) ${rightOpen && hasRight ? `${size.right}px` : "0px"}`;
  return (
    <div className="sg app" style={{ gridTemplateRows: `var(--h-title) var(--h-rtabs) ${ribbonOpen ? "var(--h-ribbon)" : "0px"} minmax(0, 1fr) var(--h-status)` }}>
      <TitleBar onSearch={() => setSearch(true)} />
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
      {search && <CommandSearch onClose={() => setSearch(false)} />}
    </div>
  );
}
