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

/// Ausgewertete Kommandozeile: `msdesk [Schema.ewf] [--bench Ergebnis.json] [--top] [--page N]`.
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
        mscore::settings::set_file(Some(std::env::temp_dir().join(format!("schemagpt-pruefstand-{}", std::process::id())).join("einstellungen.json")));
        mscore::settings::set_legacy_file(Some(std::env::temp_dir().join("schemagpt-gibt-es-nicht.ron")));
    }
    mscore::settings::init();
    // eigene Elektro-Symbole in den Firmenordner (vor dem ersten Laden der Bibliotheken)
    mscore::symbols::ensure_own_libraries();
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

/// Fensterereignisse. Schliesst das Hauptfenster, endet das Programm, auch wenn gelöste Fenster offen sind (das Layout
/// merkt sie als gelöst, beim nächsten Start kommen sie wieder). Ein gelöstes Fenster (`panel-…`, gleiche Oberfläche,
/// gleicher Kern), das der Nutzer schliesst, meldet sich beim Hauptfenster ab: dessen Reiter docken wieder an.
pub fn window_event(w: &tauri::Window, e: &tauri::WindowEvent) {
    let label = w.label();
    match e {
        tauri::WindowEvent::CloseRequested { .. } if label == "main" => MAIN_CLOSING.store(true, Ordering::SeqCst),
        tauri::WindowEvent::Destroyed if label == "main" => {
            MAIN_CLOSING.store(true, Ordering::SeqCst);
            w.app_handle().exit(0);
        }
        tauri::WindowEvent::Destroyed if label.starts_with("panel-") && !MAIN_CLOSING.load(Ordering::SeqCst) => {
            let _ = w.app_handle().emit_to("main", "panel-closed", label);
        }
        _ => {}
    }
}

/// Messlauf: Fenster vorne halten, sonst drosselt WebView2 die Bildwiederholung.
pub fn keep_on_top(app: &tauri::App) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(true);
        let _ = w.set_focus();
    }
}
