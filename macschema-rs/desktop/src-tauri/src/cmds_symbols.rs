//! Tauri-Befehle des Symbol-Explorers (linke Spalte, Reiter „Symbole“). Dünne Hülle um `mscore::symtree`:
//! der Baum der Bibliotheken, Favoriten und Zuletzt verwendet. Die Vorschaubilder holt die Oberfläche mit `symbol`
//! (`app_cmds.rs`), gesetzt wird über das Symbol-Werkzeug `tool.place`.

use crate::kern::CoreHandle;
use mscore::symtree::{self, RoleRow, SymLists, SymTree};
use tauri::State;

/// Baum aller Symbolbibliotheken: Bibliothek › Gruppe › Untergruppe › Symbol.
#[tauri::command]
pub async fn symbols_tree(core: State<'_, CoreHandle>) -> Result<SymTree, String> {
    core.call(|c| symtree::tree(&mut c.book)).await
}

/// Favoriten und zuletzt verwendete Symbole (speichert die Symbole dieser Sitzung in den Einstellungen).
#[tauri::command]
pub async fn symbols_lists(core: State<'_, CoreHandle>) -> Result<SymLists, String> {
    let session = core.call(|c| c.book.recent().to_vec()).await?;
    Ok(symtree::lists(&session))
}

/// Ein Symbol zu den Favoriten (`on`) oder heraus.
#[tauri::command]
pub async fn symbols_fav(core: State<'_, CoreHandle>, id: String, on: bool) -> Result<SymLists, String> {
    let session = core.call(|c| c.book.recent().to_vec()).await?;
    symtree::set_fav(&session, &id, on)
}

/// Rollen mit ihrem Symbol nach dem Firmenstandard (Klemme, Leiter, Verweis, Motor …); mit `choices` auch die Auswahl.
#[tauri::command]
pub async fn symbols_roles(core: State<'_, CoreHandle>, choices: bool) -> Result<Vec<RoleRow>, String> {
    core.call(move |c| symtree::roles(&mut c.book, choices)).await
}
