//! Startup, command-line options, core thread and main window.

use crate::bench::Bench;
use crate::kern::{self, CoreHandle};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State};

/// Initial page for a desktop replay.
pub struct StartPage(pub Option<i64>);
/// Keep the replay window in front.
pub struct DevMode(pub bool);

#[tauri::command]
pub fn start_page(p: State<'_, StartPage>) -> Option<i64> {
    p.0
}

/// Options for opening a schematic and running a replay.
pub struct Cli {
    pub project: Option<PathBuf>,
    pub bench: Option<PathBuf>,
    /// Keep the window in front for screenshots.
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

    /// Replay or always-on-top mode.
    pub fn is_bench(&self) -> bool {
        self.bench.is_some() || self.top
    }
}

/// Migrate existing settings on first use. Replays use isolated settings.
pub fn init_settings(is_bench: bool) {
    if is_bench {
        kxcore::settings::set_file(Some(std::env::temp_dir().join(format!("kloxy-pruefstand-{}", std::process::id())).join("einstellungen.json")));
        kxcore::settings::set_legacy_file(Some(std::env::temp_dir().join("kloxy-gibt-es-nicht.ron")));
    }
    kxcore::settings::init();
    // Install company symbols before library loading.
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

/// Start the core thread before attaching the window in setup.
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

/// Map command-line options to managed state.
pub fn states(cli: &Cli) -> (Bench, StartPage, DevMode) {
    (Bench(cli.bench.clone()), StartPage(cli.start), DevMode(cli.top))
}

/// Ignore detached window closures during shutdown to preserve the saved layout.
static MAIN_CLOSING: AtomicBool = AtomicBool::new(false);

/// Notify the main window when a detached panel or sheet closes.
fn closed_event(label: &str) -> Option<&'static str> {
    if label.starts_with("panel-") {
        Some("panel-closed")
    } else if label.starts_with("blatt-") {
        Some("sheet-closed")
    } else {
        None
    }
}

/// A close request can be cancelled while saving. Only destruction confirms shutdown.
pub fn window_event(w: &tauri::Window, e: &tauri::WindowEvent) {
    let label = w.label();
    match e {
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

/// Small requests use postMessage and a callback. Large page and list payloads use invoke.
/// Keep the session key inside the main window closure.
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

/// Configure the main window bridge for this session.
pub fn fast_ipc_script(key: &str) -> String {
    FAST_IPC.replace("__KEY__", &serde_json::to_string(key).unwrap_or_default())
}

/// Create the main window from the configured template.
pub fn main_window(app: &tauri::App) -> tauri::Result<()> {
    let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() else { return Ok(()) };
    tauri::WebviewWindowBuilder::from_config(app, &cfg)?.initialization_script(fast_ipc_script(app.invoke_key())).build()?;
    Ok(())
}

/// Keep replay windows visible to avoid WebView throttling.
pub fn keep_on_top(app: &tauri::App) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(true);
        let _ = w.set_focus();
    }
}

#[cfg(test)]
mod tests {
    /// Embed the session key as JSON.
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

    /// Detached panels and sheet tabs use different close events.
    #[test]
    fn ende_eines_fensters() {
        assert_eq!(super::closed_event("panel-3"), Some("panel-closed"));
        assert_eq!(super::closed_event("blatt-1"), Some("sheet-closed"));
        assert_eq!(super::closed_event("main"), None);
    }
}
