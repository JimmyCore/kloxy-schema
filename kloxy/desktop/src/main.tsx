import { createRoot } from "react-dom/client";
import "@fontsource-variable/geist/wght.css";
import "@fontsource-variable/geist-mono/wght.css";
import "./design/feldbus.css";
import "./design/tokens.css";
import "./design/sg.css";
import "./base.css";
import "./dock/dock.css";
import "./design/studio.css";
import "./design/sheetColors.css";
import { App } from "./App";
import { PanelWindow } from "./dock/PanelWindow";
import { startPanelBridge } from "./dock/bridge";
import { IS_PANEL, IS_SHEET_WIN } from "./dock/win";
import { SheetWindow } from "./shell/SheetWindow";

// Ohne StrictMode: die Blattansicht hängt Ereignisse direkt an die Canvas-Elemente (einmal pro Fenster).
// Gelöste Reiter laufen in eigenen Fenstern `panel-…` mit derselben App, ohne Blatt; gelöste Blatt-Tabs in `blatt-…`.
// Das gelöste Fenster verbindet sich vor dem ersten Zeichnen mit dem Hauptfenster.
if (IS_PANEL) {
  document.documentElement.classList.add("dk-detached");
  void startPanelBridge();
}

// Erst zeichnen, wenn Geist geladen ist: das Blatt beschriftet mit der Schrift der Oberfläche (Canvas lädt keine Schrift nach).
// Die Schriften liegen in der App, das dauert Millisekunden; nach 800 ms geht es auch ohne weiter.
const schriften = Promise.all([document.fonts.load('12px "Geist Variable"'), document.fonts.load('12px "Geist Mono Variable"')]);
const zeichne = () => createRoot(document.getElementById("root")!).render(IS_SHEET_WIN ? <SheetWindow /> : IS_PANEL ? <PanelWindow /> : <App />);
void Promise.race([schriften, new Promise((r) => setTimeout(r, 800))]).then(zeichne, zeichne);
