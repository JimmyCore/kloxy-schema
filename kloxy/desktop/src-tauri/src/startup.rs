//! Start des Programms: Kommandozeile, Einstellungen, Kern-Thread und Fenster-Vorbereitung.

use crate::bench::Bench;
use crate::kern::{self, CoreHandle};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State};

/// `--page N`: mit diesem Blatt starten (Prüfstand)
pub struct StartPage(pub Option<i64>);
/// Prüfstand-Modus (`--top`)
pub struct DevMode(pub bool);

#[tauri::command]
pub fn start_page(p: State<'_, StartPage>) -> Option<i64> {
    p.0
}

/// Ausgewertete Kommandozeile: `kloxy [Schema.ewf] [--bench Ergebnis.json] [--top] [--page N]`.
pub struct Cli {
    pub project: Option<PathBuf>,
    pub bench: Option<PathBuf>,
    /// `--top`: Fenster vorne halten (Bildschirmfotos im Prüfstand)
    pub top: bool,
    pub start: Option<i64>,
}

impl Cli {
    pub fn parse() -> Cli {
        let mut cli = Cli { project: None, bench: None, top: false, start: None };
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            match a.as_str() {
                "--bench" => cli.bench = args.next().map(PathBuf::from),
                "--top" => cli.top = true,
                "--page" => cli.start = args.next().and_then(|v| v.parse().ok()),
                _ if !a.starts_with("--") => cli.project = Some(PathBuf::from(a)),
                _ => {}
            }
        }
        cli
    }

    /// Prüfstand-Lauf (Messlauf oder Fenster vorne halten).
    pub fn is_bench(&self) -> bool {
        self.bench.is_some() || self.top
    }
}

/// Einstellungen laden (und bei der ersten Benutzung die des alten Programms übernehmen). Prüfstand-Läufe schreiben in eine
/// Wegwerf-Datei und lesen weder die echten Einstellungen noch die alte app.ron.
pub fn init_settings(is_bench: bool) {
    if is_bench {
        kxcore::settings::set_file(Some(std::env::temp_dir().join(format!("kloxy-pruefstand-{}", std::process::id())).join("einstellungen.json")));
        kxcore::settings::set_legacy_file(Some(std::env::temp_dir().join("kloxy-gibt-es-nicht.ron")));
    }
    kxcore::settings::init();
    // eigene Elektro-Symbole in den Firmenordner (vor dem ersten Laden der Bibliotheken)
    kxcore::symbols::ensure_own_libraries();
}

/// The app identifier (`tauri.conf.json`); WebView2 keeps the app's local storage (layout, tabs, favourites) in
/// `%LOCALAPPDATA%\<identifier>`.
const IDENTIFIER: &str = "ai.kloxy.desktop";
/// The identifier under the former product name.
const FORMER_IDENTIFIER: &str = "ch.schemagpt.desktop";

/// Moves the WebView data of the former identifier to the current one, before the first window opens.
pub fn take_over_webview_data() {
    if let Some(base) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        kxsdk::api::files::take_over(&base.join(FORMER_IDENTIFIER), &base.join(IDENTIFIER));
    }
}

/// Kern-Thread starten. Der Griff zum Fenster wird erst in `setup` gesetzt; Ereignisse des Kerns gehen bis dahin verloren.
pub fn spawn_core(project: Option<PathBuf>) -> (CoreHandle, Arc<OnceLock<AppHandle>>) {
    let cell: Arc<OnceLock<AppHandle>> = Arc::new(OnceLock::new());
    let cell2 = cell.clone();
    let core = kern::spawn(project, move |ev| {
        if let Some(h) = cell2.get() {
            let _ = h.emit(ev, ());
        }
    });
    (core, cell)
}

/// Kommandozeile → verwaltete Zustände (`Bench`, `StartPage`, `DevMode`).
pub fn states(cli: &Cli) -> (Bench, StartPage, DevMode) {
    (Bench(cli.bench.clone()), StartPage(cli.start), DevMode(cli.top))
}

/// Das Hauptfenster schliesst: ab jetzt meldet kein gelöstes Fenster mehr sein Ende (es soll gelöst gemerkt bleiben).
static MAIN_CLOSING: AtomicBool = AtomicBool::new(false);

/// Ereignis an das Hauptfenster, wenn ein gelöstes Fenster endet: `panel-…` (Reiter docken wieder an) oder `blatt-…`
/// (gelöster Blatt-Tab, der Tab geht zu).
fn closed_event(label: &str) -> Option<&'static str> {
    if label.starts_with("panel-") {
        Some("panel-closed")
    } else if label.starts_with("blatt-") {
        Some("sheet-closed")
    } else {
        None
    }
}

/// Fensterereignisse. Schliesst das Hauptfenster, endet das Programm, auch wenn gelöste Fenster offen sind (Layout und
/// Tabs merken sie als gelöst, beim nächsten Start kommen sie wieder). Ein gelöstes Fenster (gleiche Oberfläche,
/// gleicher Kern), das der Nutzer schliesst, meldet sich beim Hauptfenster ab (`closed_event`).
pub fn window_event(w: &tauri::Window, e: &tauri::WindowEvent) {
    let label = w.label();
    match e {
        tauri::WindowEvent::CloseRequested { .. } if label == "main" => MAIN_CLOSING.store(true, Ordering::SeqCst),
        tauri::WindowEvent::Destroyed if label == "main" => {
            MAIN_CLOSING.store(true, Ordering::SeqCst);
            // a saved project is written into its EWF project before the program ends
            kern::wait_for_writes(std::time::Duration::from_secs(120));
            w.app_handle().exit(0);
        }
        tauri::WindowEvent::Destroyed if !MAIN_CLOSING.load(Ordering::SeqCst) => {
            if let Some(event) = closed_event(label) {
                let _ = w.app_handle().emit_to("main", event, label);
            }
        }
        _ => {}
    }
}

/// Schnelle Spur für kleine, häufige Aufträge: Tauri schickt `invoke` über ein eigenes Protokoll
/// (`fetch` an `ipc.localhost`), das unter WebView2 je Aufruf 2,5–3,5 ms kostet. Dieselbe Nachricht über
/// `window.ipc.postMessage` (der Weg, den Tauri selbst nimmt, wenn das Protokoll fehlt) kostet 0,5 ms; die Antwort kommt
/// per `eval`. Für grosse Antworten (Blattbilder, Listen) ist das Protokoll schneller, sie bleiben bei `invoke`.
/// Der Schlüssel bleibt wie bei Tauri im Abschluss der Funktion, nur im Hauptfenster.
const FAST_IPC: &str = r#"(() => {
  const key = __KEY__;
  const post = (cmd, payload) => new Promise((resolve, reject) => {
    const I = window.__TAURI_INTERNALS__;
    const ok = I.transformCallback((r) => { I.unregisterCallback(fail); resolve(r); }, true);
    const fail = I.transformCallback((e) => { I.unregisterCallback(ok); reject(e); }, true);
    window.ipc.postMessage(JSON.stringify({ cmd, callback: ok, error: fail, payload, options: {}, __TAURI_INVOKE_KEY__: key }));
  });
  Object.defineProperty(window, "__kxPost", { value: post });
})();"#;

/// Das Startskript der schnellen Spur mit dem Schlüssel dieser Sitzung.
pub fn fast_ipc_script(key: &str) -> String {
    FAST_IPC.replace("__KEY__", &serde_json::to_string(key).unwrap_or_default())
}

/// Das Hauptfenster aus `tauri.conf.json` (dort `create: false`), mit der schnellen Spur.
pub fn main_window(app: &tauri::App) -> tauri::Result<()> {
    let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() else { return Ok(()) };
    tauri::WebviewWindowBuilder::from_config(app, &cfg)?.initialization_script(fast_ipc_script(app.invoke_key())).build()?;
    Ok(())
}

/// Messlauf: Fenster vorne halten, sonst drosselt WebView2 die Bildwiederholung.
pub fn keep_on_top(app: &tauri::App) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(true);
        let _ = w.set_focus();
    }
}

#[cfg(test)]
mod tests {
    /// Der Schlüssel steht als JSON-Text im Skript, kein Platzhalter bleibt, die Nachricht trägt ihn wie bei Tauri.
    #[test]
    fn schnelle_spur_traegt_den_schluessel() {
        let s = super::fast_ipc_script("ab\"c");
        assert!(s.contains(r#"const key = "ab\"c";"#));
        assert!(!s.contains("__KEY__"));
        assert!(s.contains("__TAURI_INVOKE_KEY__: key"));
        assert!(s.contains("window.ipc.postMessage"));
    }

    /// The identifier the WebView data is moved to is the one the app runs with.
    #[test]
    fn webview_data_moves_to_the_app_identifier() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"], super::IDENTIFIER);
    }

    /// Gelöste Reiter docken an, gelöste Blatt-Tabs gehen zu; das Hauptfenster meldet nichts an sich selbst.
    #[test]
    fn ende_eines_fensters() {
        assert_eq!(super::closed_event("panel-3"), Some("panel-closed"));
        assert_eq!(super::closed_event("blatt-1"), Some("sheet-closed"));
        assert_eq!(super::closed_event("main"), None);
    }
}
