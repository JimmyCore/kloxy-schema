// Gelöstes Fenster (`panel-…`): zeigt die Reiter, die das Layout diesem Fenster gibt, mit Knopf „Andocken“. Kein Blatt,
// keine Befehlszeile: was das Blatt braucht, geht über die Brücke ans Hauptfenster (Befehle, Sprünge, Auswahl).
// Tastenkürzel mit Strg, Alt oder Funktionstaste gelten wie im Hauptfenster (Strg+Z, Strg+S, Strg+L …).

import { emitTo } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { KEYS, keyName } from "../App";
import { bindKernel, runCommand } from "../commands/registry";
import { loadSettings } from "../commands/settings";
import { core } from "../ipc";
import { checkUi } from "../sheet/checkState";
import { focusChatInput } from "../shell/Chat";
import { focusSymbolSearch } from "../shell/SymbolExplorer";
import { store, view } from "../state";
import { onFocusRequest, onSettingsBroadcast, startPanelBridge } from "./bridge";
import { AttachButton, DockGroup } from "./DockArea";
import { DockDragLayer } from "./drag";
import { dock, useDock } from "./store";
import { windowTitle } from "./windows";
import { WINDOW_LABEL } from "./win";

/** Lage und Grösse an das Hauptfenster melden (physische Pixel), damit es das Fenster beim nächsten Start dorthin legt. */
async function reportGeometry() {
  const w = getCurrentWindow();
  try {
    if (await w.isMinimized()) return;
    const [p, s] = await Promise.all([w.outerPosition(), w.innerSize()]);
    // minimiert meldet Windows -32000: nicht merken
    if (p.x < -10000 || p.y < -10000 || s.width < 50 || s.height < 50) return;
    await emitTo("main", "ui-geom", { label: WINDOW_LABEL, rect: { x: p.x, y: p.y, w: s.width, h: s.height } });
  } catch {
    // ohne Fensterangaben: nichts merken
  }
}

export function PanelWindow() {
  const tabs = useDock((s) => s.zones[WINDOW_LABEL]);
  const [ready, setReady] = useState(false);
  const title = tabs?.length ? windowTitle(tabs) : "";
  useEffect(() => {
    if (title) document.title = title;
  }, [title]);
  useEffect(() => {
    let timer: number | undefined;
    const report = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void reportGeometry(), 300);
    };
    const w = getCurrentWindow();
    // sofort anmelden: eine Fokusbitte gleich nach dem Lösen (Strg+L) darf nicht verloren gehen
    const offFocus = onFocusRequest((tab) => {
      if (tab === "chat") requestAnimationFrame(focusChatInput);
      else if (tab === "symbole") focusSymbolSearch();
    });
    const offSettings = onSettingsBroadcast(() => void loadSettings());
    void (async () => {
      await startPanelBridge();
      setReady(true);
      bindKernel(await core.implemented().catch(() => [] as string[]));
      await loadSettings();
      await w.onMoved(report).catch(() => undefined);
      await w.onResized(report).catch(() => undefined);
      report();
      // Prüfstand (--page): Zustand per DevTools-Protokoll lesbar wie im Hauptfenster
      if ((await core.startPage().catch(() => null)) != null) (window as unknown as { __sg: unknown }).__sg = { store, dock, checkUi, view, runCommand, label: WINDOW_LABEL };
    })();
    const onKey = (e: KeyboardEvent) => {
      const t = e.target instanceof Element ? (e.target as HTMLElement) : null;
      if (t?.closest?.("input, textarea, [contenteditable]")) return;
      if (t?.closest?.('[role="dialog"], [role="menu"]')) return;
      const chord = e.ctrlKey || e.altKey || e.metaKey || /^F\d{1,2}$/.test(e.key);
      if (!chord) return;
      const id = KEYS[keyName(e)];
      if (!id) return;
      e.preventDefault();
      runCommand(id);
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.clearTimeout(timer);
      offFocus();
      offSettings();
    };
  }, []);
  return (
    <div className="sg dk-float">
      {tabs && tabs.length > 0 ? (
        <DockGroup zone={WINDOW_LABEL} style={{ flex: "1 1 0" }} tools={<AttachButton label={WINDOW_LABEL} />} />
      ) : (
        <div className="sg-muted" style={{ padding: 12, fontSize: 13 }}>{ready ? "Dieses Fenster hat keine Reiter mehr." : "Verbinde mit dem Hauptfenster …"}</div>
      )}
      <DockDragLayer />
    </div>
  );
}
