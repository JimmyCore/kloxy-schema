//! Tauri-Befehle des Symbol-Explorers (linke Spalte, Reiter „Symbole“). Dünne Hülle um `kxcore::symtree`:
//! der Baum der Bibliotheken, Favoriten und Zuletzt verwendet. Die Vorschaubilder holt die Oberfläche mit `symbol`
//! (`app_cmds.rs`), gesetzt wird über das Symbol-Werkzeug `tool.place`.

use crate::kern::CoreHandle;
use kxcore::symbols::SymHit;
use kxcore::symtree::{self, RoleRow, SymLists, SymTree, SymbolBrowser};
use serde::Serialize;
use tauri::State;

/// Baum aller Symbolbibliotheken: Bibliothek › Gruppe › Untergruppe › Symbol.
#[tauri::command]
pub async fn symbols_tree(core: State<'_, CoreHandle>) -> Result<SymTree, String> {
    core.call(|c| symtree::tree(&mut c.doc.book)).await
}

/// Favoriten und zuletzt verwendete Symbole (speichert die Symbole dieser Sitzung in den Einstellungen).
#[tauri::command]
pub async fn symbols_lists(core: State<'_, CoreHandle>) -> Result<SymLists, String> {
    let session = core.call(|c| c.doc.book.recent().to_vec()).await?;
    Ok(symtree::lists(&session))
}

/// Ein Symbol zu den Favoriten (`on`) oder heraus.
#[tauri::command]
pub async fn symbols_fav(core: State<'_, CoreHandle>, id: String, on: bool) -> Result<SymLists, String> {
    let session = core.call(|c| c.doc.book.recent().to_vec()).await?;
    symtree::set_fav(&session, &id, on)
}

/// Rollen mit ihrem Symbol nach dem Firmenstandard (Klemme, Leiter, Verweis, Motor …); mit `choices` auch die Auswahl.
#[tauri::command]
pub async fn symbols_roles(core: State<'_, CoreHandle>, choices: bool) -> Result<Vec<RoleRow>, String> {
    core.call(move |c| symtree::roles(&mut c.doc.book, choices)).await
}

/// Symbolsuche für Explorer und Einfg (dieselbe wie Wähler und KI): `principle` die Blattart, `None` egal; `max` 0: alle.
#[tauri::command]
pub async fn symbols_find(core: State<'_, CoreHandle>, query: String, principle: Option<bool>, max: usize) -> Result<Vec<SymHit>, String> {
    core.call(move |c| c.doc.book.search_symbols(&query, principle, max)).await
}

/// Einordnung eines Symbols: Fachgruppe (gesetzt oder aus dem Symbol) und eigene Suchwörter.
#[derive(Serialize)]
pub struct SymPlace {
    /// Fachgruppe, die gilt
    pub fach: String,
    /// Fachgruppe ohne Eintrag der Begleitdatei (aus dem Symbol)
    pub auto: String,
    /// in der Begleitdatei gesetzt
    pub set: bool,
    pub words: Vec<String>,
    /// Familie in der Begleitdatei: leer aus dem Namen, `-` keine, sonst ihr Name
    pub familie: String,
    /// Name der Variante in der Begleitdatei (leer: aus dem Namen)
    pub variante: String,
    /// Familie, die gilt (leer: steht allein), und Name der Variante darin
    pub family: String,
    pub variant: String,
    /// alle Varianten der Familie, dieses Symbol eingeschlossen
    pub variants: Vec<kxcore::symbols::SymVariant>,
}

/// Einordnung eines Symbols lesen (Symbol-Editor).
#[tauri::command]
pub async fn symbols_place_get(core: State<'_, CoreHandle>, id: String) -> Result<SymPlace, String> {
    core.call(move |c| {
        let info = c.doc.book.find(&id).ok_or_else(|| format!("Symbol «{id}» nicht gefunden."))?;
        let e = c.doc.book.einordnung();
        let entry = e.get(&id).cloned().unwrap_or_default();
        let fam = c.doc.book.family(&id);
        let principle = c.doc.book.principle_of(&info);
        Ok(SymPlace {
            fach: e.fach_as(&info, principle).into(),
            auto: kxsdk::api::symbols::groups::classify_as(&info, principle).into(),
            set: !entry.fach.is_empty(),
            words: entry.woerter,
            familie: entry.familie,
            variante: entry.variante,
            family: fam.as_ref().map(|m| m.title.clone()).unwrap_or_default(),
            variant: fam.map(|m| m.label).unwrap_or_default(),
            variants: c.doc.book.variants(&id),
        })
    })
    .await?
}

/// Einordnung eines Symbols setzen (Begleitdatei im Firmenordner): Fachgruppe (leer: aus dem Symbol), Suchwörter,
/// Familie (leer: aus dem Namen, `-`: keine) und Name der Variante.
#[tauri::command]
pub async fn symbols_place_set(core: State<'_, CoreHandle>, id: String, fach: String, words: Vec<String>, familie: String, variante: String) -> Result<(), String> {
    core.call(move |c| c.doc.book.set_einordnung(&id, &kxsdk::api::symbols::groups::Entry { fach, woerter: words, familie, variante })).await?
}

/// Bibliotheken in ihrer Reihenfolge mit Name, ein/aus, Zahl und ausgeblendeten Doppeln (Einstellungen › Bibliotheken).
#[tauri::command]
pub async fn symbols_libraries(core: State<'_, CoreHandle>) -> Result<kxcore::symlibs::LibList, String> {
    core.call(|c| kxcore::symlibs::list(&mut c.doc.book)).await
}

/// Reihenfolge (die Liste), Namen und ein/aus der Bibliotheken setzen, dazu ob fremde Symbole mit eigener Fassung
/// angeboten werden.
#[tauri::command]
pub async fn symbols_libraries_set(core: State<'_, CoreHandle>, prefs: Vec<kxsdk::api::symbols::libs::LibPref>, show_duplicates: bool) -> Result<kxcore::symlibs::LibList, String> {
    core.call(move |c| kxcore::symlibs::set(c, prefs, show_duplicates)).await?
}

/// Einen Bibliotheksordner (`….ewl`) hinzufügen.
#[tauri::command]
pub async fn symbols_library_add(core: State<'_, CoreHandle>, path: String) -> Result<kxcore::symlibs::LibList, String> {
    core.call(move |c| kxcore::symlibs::add(c, std::path::Path::new(&path))).await?
}

/// Einen hinzugefügten Bibliotheksordner wieder entfernen.
#[tauri::command]
pub async fn symbols_library_remove(core: State<'_, CoreHandle>, path: String) -> Result<kxcore::symlibs::LibList, String> {
    core.call(move |c| kxcore::symlibs::remove(c, std::path::Path::new(&path))).await?
}

/// Artikel für die Symbolsuche (Explorer, Einfg): Katalog und Artikeldaten nach Typ, Nummer, Hersteller, Bezeichnung,
/// je mit dem Symbol, das «Setzen» (`tool.place.article`) nimmt. `max` 0: alle.
#[tauri::command]
pub async fn symbols_articles(core: State<'_, CoreHandle>, query: String, max: usize) -> Result<Vec<kxdocs::articles::ArtHit>, String> {
    core.call(move |c| c.doc.find_articles(&query, max, &kxcore::articles::ArtSources::default())).await
}
