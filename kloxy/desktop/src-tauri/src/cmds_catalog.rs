//! Tauri-Befehle der Fenster „Katalog pflegen“ und „Symbol-Editor“. Dünne Hülle um `kxcore::catalog_edit` und
//! `kxcore::symbol_edit`; die Fachlogik steht im Kern. Der Katalog braucht das offene Schema nicht, der Symbol-Editor
//! liest dessen Auswahl (darum läuft er auf dem Kern-Thread). Keiner der Befehle ändert das Schema.

use crate::kern::CoreHandle;
use kxcore::catalog_edit::{self, CatalogList, ImportDone, ImportPreview, ImportRequest, ProductInput, SaveOut};
use kxcore::devtype_edit::{self, DevTypeRow, DeviceType, PartSymbol, TypeView};
use kxcore::symbol_edit::{self, EditInput, SaveInput, SavedSymbol, SymUse, SymbolDraw, SymbolOverview};
use kxcore::symbol_io::{self, DrawingImport, ExportResult, ExportScope, ImportChoice, ImportPlan, ImportResult, ImportSource, ImportTarget};
use kxcore::symbols::RoleUse;
use std::path::PathBuf;
use tauri::State;

fn dir_of(dir: &Option<String>) -> Option<PathBuf> {
    dir.as_ref().map(|d| d.trim()).filter(|d| !d.is_empty()).map(PathBuf::from)
}

// ---------------------------------------------------------------- Katalog pflegen

/// Typen und Produkte, die auf die Suche passen (`dir` leer = Katalog der Firma).
#[tauri::command]
pub async fn cat_list(dir: Option<String>, query: String, type_id: Option<String>, include_deprecated: bool) -> Result<CatalogList, String> {
    Ok(catalog_edit::list(dir_of(&dir).as_deref(), &query, type_id.as_deref(), include_deprecated))
}

#[tauri::command]
pub async fn cat_product_save(dir: Option<String>, input: ProductInput) -> Result<SaveOut, String> {
    catalog_edit::save_from_form(dir_of(&dir).as_deref(), &input)
}

/// `kind`: `produkt` oder `typ`; `status`: `entwurf`, `freigegeben` oder `abgekuendigt`.
#[tauri::command]
pub async fn cat_status(dir: Option<String>, kind: String, id: String, status: String, successor: Option<String>) -> Result<u32, String> {
    catalog_edit::set_status_text(dir_of(&dir).as_deref(), &kind, &id, &status, successor.as_deref())
}

/// „Löschen“: abkündigen; `hard` entfernt einen Entwurf endgültig.
#[tauri::command]
pub async fn cat_delete(dir: Option<String>, id: String, hard: bool, successor: Option<String>) -> Result<String, String> {
    catalog_edit::delete_product(dir_of(&dir).as_deref(), &id, hard, successor.as_deref())
}

#[tauri::command]
pub async fn cat_import_preview(dir: Option<String>, req: ImportRequest) -> Result<ImportPreview, String> {
    catalog_edit::import_preview(dir_of(&dir).as_deref(), &req)
}

#[tauri::command]
pub async fn cat_import_apply(dir: Option<String>, req: ImportRequest) -> Result<ImportDone, String> {
    catalog_edit::import_apply(dir_of(&dir).as_deref(), &req)
}

/// Schreibt die Produkte als CSV für Excel; Rückgabe: Anzahl Zeilen.
#[tauri::command]
pub async fn cat_export(dir: Option<String>, file: String, query: String, type_id: Option<String>, include_deprecated: bool) -> Result<usize, String> {
    catalog_edit::export_csv(dir_of(&dir).as_deref(), std::path::Path::new(&file), &query, type_id.as_deref(), include_deprecated)
}

// ---------------------------------------------------------------- Symbol-Editor

/// Bibliotheken, Symbole der gewählten (`library` leer = Firmenbibliothek), Gruppen und die Auswahl im Blatt.
#[tauri::command]
pub async fn sym_overview(core: State<'_, CoreHandle>, library: Option<String>, query: String) -> Result<SymbolOverview, String> {
    core.call(move |c| symbol_edit::overview(c, library.as_deref().map(str::trim).filter(|l| !l.is_empty()), &query, false)).await
}

/// Auswahl (oder Vorlage) als neues Symbol der Firmenbibliothek speichern.
#[tauri::command]
pub async fn sym_save(core: State<'_, CoreHandle>, input: SaveInput) -> Result<SavedSymbol, String> {
    core.call_r(move |c| symbol_edit::save_selection(c, &input)).await
}

#[tauri::command]
pub async fn sym_edit(core: State<'_, CoreHandle>, input: EditInput) -> Result<SavedSymbol, String> {
    core.call_r(move |c| symbol_edit::edit_symbol(c, &input)).await
}

/// Zeichnung, Anschlüsse und Felder eines Symbols für die Zeichenfläche; `library` leer: in allen Bibliotheken suchen.
#[tauri::command]
pub async fn sym_draw(core: State<'_, CoreHandle>, id: String, library: Option<String>) -> Result<SymbolDraw, String> {
    core.call_r(move |c| symbol_edit::symbol_draw(c, &id, library.as_deref())).await
}

/// Vorlage einer Art (Gerät, Hauptelement, Kontakt …) als Zeichnung für ein neues Symbol; `letter`: Kennbuchstabe.
#[tauri::command]
pub async fn sym_template(key: String, letter: String) -> Result<SymbolDraw, String> {
    symbol_edit::template_draw(&key, &letter)
}

// ---------------------------------------------------------------- Gerätetyp

/// Gerätetypen des Katalogs (`dir` leer = Katalog der Firma).
#[tauri::command]
pub async fn devtype_list(dir: Option<String>) -> Result<Vec<DevTypeRow>, String> {
    Ok(devtype_edit::list_types(dir_of(&dir).as_deref()))
}

#[tauri::command]
pub async fn devtype_load(dir: Option<String>, id: String) -> Result<DeviceType, String> {
    devtype_edit::load_type(dir_of(&dir).as_deref(), &id)
}

/// Neuer, noch nicht gespeicherter Gerätetyp; die Kennung kommt aus Hersteller und Typ.
#[tauri::command]
pub async fn devtype_new(maker: String, typ: String, name: String) -> Result<DeviceType, String> {
    devtype_edit::new_type(&maker, &typ, &name)
}

/// A new, unsaved draft type from an article of the catalog: its terminal picture, all estimated.
#[tauri::command]
pub async fn devtype_from_article(article: String) -> Result<DeviceType, String> {
    devtype_edit::from_article(None, &article)
}

/// Teilsymbole mit ihren Pins aus den Bibliotheken und der Befund der Vollständigkeit.
#[tauri::command]
pub async fn devtype_view(core: State<'_, CoreHandle>, device_type: DeviceType, library: Option<String>) -> Result<TypeView, String> {
    core.call_r(move |c| devtype_edit::type_view(c, &device_type, library.as_deref())).await
}

/// Teilsymbol aus der Bibliothek, Pins nach Namen zugeordnet (geschätzt).
#[tauri::command]
pub async fn devtype_add_part(core: State<'_, CoreHandle>, device_type: DeviceType, symbol: String, library: Option<String>) -> Result<PartSymbol, String> {
    core.call_r(move |c| devtype_edit::add_part(c, &device_type, &symbol, library.as_deref())).await
}

/// Speichert den Typ; `created` für einen neuen, sonst gegen die geladene Version. Gibt die neue Version.
#[tauri::command]
pub async fn devtype_save(dir: Option<String>, device_type: DeviceType, created: bool) -> Result<u32, String> {
    devtype_edit::save_type(dir_of(&dir).as_deref(), device_type, created)
}

/// Wie viele Geräte des offenen Schemas das Symbol benutzen.
#[tauri::command]
pub async fn sym_uses(core: State<'_, CoreHandle>, id: String) -> Result<usize, String> {
    core.call(move |c| symbol_edit::project_uses(c, &id)).await
}

/// Geräte des offenen Schemas mit diesem Symbol (Blatt, Handle, Kennzeichen), «Im Schema suchen».
#[tauri::command]
pub async fn sym_devices(core: State<'_, CoreHandle>, id: String) -> Result<Vec<SymUse>, String> {
    core.call(move |c| symbol_edit::project_devices(c, &id)).await
}

/// Rollen, für die das Symbol eine eigene Fassung des heutigen Symbols ist.
#[tauri::command]
pub async fn sym_role_offers(core: State<'_, CoreHandle>, id: String) -> Result<Vec<RoleUse>, String> {
    core.call(move |c| c.doc.book.role_offers(&id)).await
}

/// Das Symbol für diese Rollen in den Firmenstandard eintragen.
#[tauri::command]
pub async fn sym_use_for_roles(core: State<'_, CoreHandle>, id: String, keys: Vec<String>) -> Result<String, String> {
    core.call_r(move |c| symbol_edit::use_for_roles(c, &id, &keys)).await
}

/// Symbol in die Firmenbibliothek kopieren (Elektro oder Prinzip), danach frei änderbar.
#[tauri::command]
pub async fn sym_copy(core: State<'_, CoreHandle>, id: String) -> Result<SavedSymbol, String> {
    core.call_r(move |c| symbol_edit::copy_symbol(c, &id, None)).await
}

#[tauri::command]
pub async fn sym_delete(core: State<'_, CoreHandle>, id: String, library: Option<String>, force: bool) -> Result<String, String> {
    core.call_r(move |c| symbol_edit::delete_symbol(c, &id, library.as_deref().unwrap_or(""), force)).await
}

// ---------------------------------------------------------------- Symbole ein- und ausgeben

/// Bibliothek, Sektor, Gruppe oder Symbol als Paket (`.kloxysym`) oder `.ewl`-Ordner ausgeben.
#[tauri::command]
pub async fn sym_export(scope: ExportScope, to: String) -> Result<ExportResult, String> {
    symbol_io::export_symbols(&scope, &PathBuf::from(to))
}

/// Vorschau des Einlesens: Zielkennungen und Konflikte, schreibt nichts.
#[tauri::command]
pub async fn sym_import_preview(core: State<'_, CoreHandle>, source: ImportSource, target: ImportTarget) -> Result<ImportPlan, String> {
    core.call_r(move |c| symbol_io::import_preview(c, &source, &target)).await
}

/// Symbole einlesen; `choices` überstimmen die vorgeschlagene Handlung.
#[tauri::command]
pub async fn sym_import_apply(core: State<'_, CoreHandle>, source: ImportSource, target: ImportTarget, choices: Vec<ImportChoice>) -> Result<ImportResult, String> {
    core.call_r(move |c| symbol_io::import_apply(c, &source, &target, &choices)).await
}

/// DXF- oder SVG-Zeichnung als Formen für die Zeichenfläche des Symbol-Editors.
#[tauri::command]
pub async fn sym_import_drawing(path: String) -> Result<DrawingImport, String> {
    symbol_io::import_drawing(&PathBuf::from(path))
}

#[tauri::command]
pub fn engineering_entries() -> serde_json::Value {
    catalog_edit::engineering::entries()
}

#[tauri::command]
pub fn engineering_check(entry: catalog_edit::engineering::Entry, save: bool) -> Result<serde_json::Value, String> {
    catalog_edit::engineering::check(entry, save)
}
