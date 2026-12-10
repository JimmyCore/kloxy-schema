//! Tauri-Befehle für Bearbeiten und Navigation: Trefferliste der Suche, Ziel von F2, Sprungbitte (Verweise folgen,
//! Treffer anspringen, Einfügen), Web-Adressen öffnen. Dünne Hülle um `kxcore::{search, xlink, clipboard}`; geändert
//! wird über die Kernbefehle `edit.*` und `xlink.*` (`exec_arg`), diese Befehle lesen nur.

use crate::kern::CoreHandle;
use kxcore::search::{RenameTarget, SearchQuery, SearchResult};
use kxcore::xlink::Goto;
use tauri::State;

/// Treffer von `query` auf allen Blättern.
#[tauri::command]
pub async fn search_find(core: State<'_, CoreHandle>, query: SearchQuery) -> Result<SearchResult, String> {
    core.call(move |c| c.doc.search(&query)).await
}

/// Was F2 ändert (freier Text oder Kennzeichen), `None` = nichts Passendes gewählt.
#[tauri::command]
pub async fn rename_target(core: State<'_, CoreHandle>) -> Result<Option<RenameTarget>, String> {
    core.call(|c| c.rename_target()).await
}

/// Offene Sprungbitte des Kerns (nach einem Befehl wie `xlink.follow`, `edit.find`, `edit.paste`); wird dabei geleert.
#[tauri::command]
pub async fn edit_goto(core: State<'_, CoreHandle>) -> Result<Option<Goto>, String> {
    core.call(|c| c.take_goto()).await
}

/// Anzahl der Objekte in der Zwischenablage (`None` = leer).
#[tauri::command]
pub async fn clip_info(core: State<'_, CoreHandle>) -> Result<Option<usize>, String> {
    core.call(|c| c.clip_info()).await
}

/// Web-Adresse im Standardbrowser öffnen. Nur http und https; das Betriebssystem bekommt die Adresse als ein Argument.
#[tauri::command(async)]
pub fn open_url(url: String) -> Result<(), String> {
    let u = url.trim();
    let lower = u.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) || u.chars().any(|c| c.is_control() || c.is_whitespace()) || u.len() > 2000 {
        return Err("Nur Web-Adressen mit http:// oder https:// werden geöffnet.".into());
    }
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("rundll32").arg("url.dll,FileProtocolHandler").arg(u).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(u).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(u).spawn();
    r.map(|_| ()).map_err(|e| format!("Der Browser liess sich nicht starten: {e}"))
}
