//! Import and export of symbols as AI tools. The same logic as the window "Symbole einlesen" and the
//! context menu of the explorer (`crate::symbol_io`); only input and answer are here.
//!
//! - `list_symbol_libraries`: all loaded libraries in their order with name, folder, sectors, groups, count,
//!   on/off, hidden duplicates and whether they are writable (`crate::symlibs`).
//! - `preview_symbol_import`: what an import would do (target ids, conflicts), writes nothing.
//! - `import_symbols`: reads a package, an `.ewl` folder, an `.ews` or the symbols of the open project.
//!   Only what is in `replace` is replaced; otherwise a symbol with a taken id gets the next free number,
//!   and equal symbols are skipped.
//! - `export_symbols`: outputs a library, a sector, a group or a symbol as a package or `.ewl` folder,
//!   never overwrites.
//!
//! Libraries are not sheets: importing is no proposal to accept, it writes at once. So the tool never replaces
//! unasked.

use crate::base::symtree;
use crate::base::symtree::SymbolBrowser;
use crate::symbol_io::{self as io, ExportScope, ImportAction, ImportChoice, ImportSource, ImportTarget, PACKAGE_EXT};
use crate::workspace::{Document, Workspace};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Input of `preview_symbol_import` and `import_symbols` (the same, so that the preview shows what is imported).
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ImportSymbols {
    /// ganzer Pfad zu einem Paket (.kloxysym), einem Bibliotheksordner (.ewl) oder einem Symbol (.ews); 'projekt' = die Symbole, die im offenen Schema stecken (Kundenschema ohne Bibliothek)
    pub source: String,
    /// Ziel: Name einer beschreibbaren Bibliothek (z. B. 'Firma Elektro'), ein neuer Name (neue Bibliothek im Firmenordner, Kennungen bleiben) oder ein Ordner; leer = neue Bibliothek mit dem Namen der Quelle
    #[serde(default)]
    pub library: String,
    /// Gruppe im Ziel (1–3 Grossbuchstaben/Ziffern, z. B. 'IK'); leer = die Gruppen der Quelle
    #[serde(default)]
    pub group: String,
    /// Name einer neuen Gruppe, z. B. 'Import Kunde'
    #[serde(default)]
    pub group_name: String,
    /// nur diese Kennungen der Quelle
    #[serde(default)]
    pub only: Vec<String>,
    /// diese Kennungen im Ziel ersetzen. Nur, wenn der Nutzer das Ersetzen ausdrücklich verlangt.
    #[serde(default)]
    pub replace: Vec<String>,
    /// diese Kennungen nicht einlesen
    #[serde(default)]
    pub skip: Vec<String>,
}

/// Input of `export_symbols`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ExportSymbols {
    /// Name einer geladenen Bibliothek, z. B. 'Firma Elektro'
    pub library: String,
    /// Sektor-Code, z. B. 'FE'
    #[serde(default)]
    pub sector: String,
    /// Gruppen-Code, z. B. 'K'
    #[serde(default)]
    pub group: String,
    /// Kennung eines Symbols, z. B. 'FEK001'
    #[serde(default)]
    pub symbol: String,
    /// ganzer Pfad: Datei auf .kloxysym oder Ordner
    pub to: String,
}

fn ids(v: &[String]) -> Vec<String> {
    v.iter().map(|s| s.trim().to_ascii_uppercase()).filter(|s| !s.is_empty()).collect()
}

fn lib_name(p: &Path) -> String {
    p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// Folder of a loaded library by name ("Firma Elektro", also with `.ewl`) or a folder.
fn loaded(w: &Workspace, name: &str) -> Option<PathBuf> {
    let n = name.trim().trim_end_matches(".ewl").trim_end_matches(".EWL");
    w.doc.book.libraries().iter().map(|l| l.root.clone()).find(|r| lib_name(r).eq_ignore_ascii_case(n) || crate::edit::symbol_edit::same_path(r, Path::new(name.trim())))
}

fn source_of(a: &ImportSymbols) -> Result<ImportSource, String> {
    match a.source.trim() {
        "" => Err("Parameter 'source' fehlt: Pfad zu .kloxysym, .ewl oder .ews, oder 'projekt'.".into()),
        s if s.eq_ignore_ascii_case("projekt") || s.eq_ignore_ascii_case("project") => Ok(ImportSource::Projekt),
        s => {
            let p = Path::new(s);
            if !p.is_absolute() {
                return Err(format!("„{s}“: bitte den ganzen Pfad (z. B. C:\\Users\\…\\Kunde.ewl)."));
            }
            if !p.exists() {
                return Err(format!("{s} gibt es nicht."));
            }
            Ok(ImportSource::Datei { path: s.to_string() })
        }
    }
}

fn target_of(w: &Workspace, a: &ImportSymbols) -> ImportTarget {
    let lib = a.library.trim();
    let library = match loaded(w, lib) {
        Some(p) if !lib.is_empty() => p.display().to_string(),
        _ => lib.to_string(),
    };
    ImportTarget { library, group: a.group.trim().to_ascii_uppercase(), group_name: a.group_name.trim().to_string() }
}

/// The choice per symbol from `only`, `replace` and `skip` (ids of the source).
fn choices_of(a: &ImportSymbols, all: &[String]) -> Result<Vec<ImportChoice>, String> {
    let only = ids(&a.only);
    let replace = ids(&a.replace);
    let skip = ids(&a.skip);
    let unknown: Vec<&String> = only.iter().chain(&replace).chain(&skip).filter(|i| !all.iter().any(|a| a.eq_ignore_ascii_case(i))).collect();
    if !unknown.is_empty() {
        return Err(format!("Diese Kennungen gibt es in der Quelle nicht: {}. Lies sie mit preview_symbol_import.", unknown.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let mut out = Vec::new();
    for id in all {
        let up = id.to_ascii_uppercase();
        let action = if skip.contains(&up) || (!only.is_empty() && !only.contains(&up)) {
            ImportAction::Ueberspringen
        } else if replace.contains(&up) {
            ImportAction::Ersetzen
        } else {
            continue;
        };
        out.push(ImportChoice { id: id.clone(), action });
    }
    Ok(out)
}

fn action_word(a: ImportAction) -> &'static str {
    match a {
        ImportAction::Neu => "übernehmen",
        ImportAction::Ersetzen => "ersetzen",
        ImportAction::Ueberspringen => "überspringen",
    }
}

impl Workspace {
    /// AI tools for symbol libraries (see module header).
    /// `search_symbols`: the same search as explorer and Insert (`SymbolBook::find_symbols`), with company folder,
    /// sidecar file and count; symbols of the task's sheet kind first.
    pub(crate) fn ai_search_symbols(&mut self, si: usize, a: kxsdk::api::tools::args::SearchSymbols) -> Result<(Value, String), String> {
        let terms = a.terms()?;
        if self.doc.book.index().is_empty() {
            return Err("Keine Symbolbibliothek geladen (Datei > Symbolbibliothek hinzufügen)".into());
        }
        let page = self.ai.sessions[si].ctx_page;
        let principle = self.doc.book().is_some_and(|b| b.is_principle(page));
        let idx = self.doc.book.index();
        Ok(kxsdk::api::tools::symbol_search(&terms, |q, max| {
            let mut hits: Vec<Value> = Vec::new();
            for h in &self.doc.book.search_symbols(q, Some(principle), max) {
                let Some(s) = idx.iter().find(|s| s.id == h.id) else { continue };
                // family: the other variants with id (contactor -10/-01/-11)
                let fam = self.doc.book.family(&h.id);
                let variants: Vec<(String, String)> = h.variants.iter().map(|v| (v.id.clone(), v.label.clone())).collect();
                let mut hit = kxsdk::api::tools::sym_hit_json(s, &h.fach, h.own, fam.as_ref(), &variants);
                hit["meaning"] = json!(h.meaning);
                hit["library"] = json!(h.library);
                hits.push(hit);
            }
            hits
        }))
    }

    /// `preview_symbol_import`: what `import_symbols` would do, without writing.
    pub(crate) fn ai_preview_symbol_import(&mut self, input: ImportSymbols) -> Result<(Value, String), String> {
        let (source, target) = (source_of(&input)?, target_of(self, &input));
        let plan = io::import_preview(self, &source, &target)?;
        let all: Vec<String> = plan.rows.iter().map(|r| r.id.clone()).collect();
        let choices = choices_of(&input, &all)?;
        let rows: Vec<Value> = plan
            .rows
            .iter()
            .map(|r| {
                let a = choices.iter().find(|c| c.id == r.id).map(|c| c.action).unwrap_or(r.action);
                let to = match a {
                    ImportAction::Ueberspringen => "",
                    ImportAction::Ersetzen => r.id.as_str(),
                    ImportAction::Neu if r.target_id.is_empty() => "neue Nummer",
                    ImportAction::Neu => r.target_id.as_str(),
                };
                json!({ "id": r.id, "name": r.name, "kind": r.kind, "conflict": r.conflict, "same": r.same, "known": r.known, "action": action_word(a), "target_id": to })
            })
            .collect();
        let conflicts = plan.rows.iter().filter(|r| r.conflict && !r.same).count();
        let n = rows.len();
        Ok((
            json!({
                "library": plan.library, "library_name": plan.library_name, "new_library": plan.new_library,
                "sector": plan.sector.0, "symbols": rows, "unreadable": plan.unreadable,
                "note": if conflicts > 0 { format!("{conflicts} Kennungen sind im Ziel schon mit einem anderen Symbol besetzt: ohne Angabe bekommen sie eine neue Nummer. Ersetzen nur mit 'replace', wenn der Nutzer es verlangt.") } else { String::new() }
            }),
            format!("Vorschau: {n} Symbole nach {}", plan.library_name),
        ))
    }

    /// `import_symbols`: import and write at once.
    pub(crate) fn ai_import_symbols(&mut self, input: ImportSymbols) -> Result<(Value, String), String> {
        let (source, target) = (source_of(&input)?, target_of(self, &input));
        let plan = io::import_preview(self, &source, &target)?;
        let all: Vec<String> = plan.rows.iter().map(|r| r.id.clone()).collect();
        let choices = choices_of(&input, &all)?;
        let r = io::import_apply(self, &source, &target, &choices)?;
        let written: Vec<Value> = r.written.iter().map(|(a, b)| json!({ "from": a, "id": b })).collect();
        Ok((json!({ "ok": true, "library": r.library, "written": written, "skipped": r.skipped, "message": r.message }), r.message))
    }

    /// `export_symbols`: output as a package or `.ewl` folder.
    pub(crate) fn ai_export_symbols(&mut self, input: ExportSymbols) -> Result<(Value, String), String> {
        let lib = input.library.trim();
        let root = loaded(self, lib).or_else(|| Some(PathBuf::from(lib)).filter(|p| p.is_absolute() && p.join("_index.txt").is_file())).ok_or_else(|| {
            let names: Vec<String> = self.doc.book.libraries().iter().map(|l| lib_name(&l.root)).collect();
            format!("Die Bibliothek „{lib}“ ist nicht geladen. Geladen sind: {}.", names.join(", "))
        })?;
        let to = Path::new(input.to.trim());
        if !to.is_absolute() {
            return Err("Parameter 'to': ganzer Pfad, auf .kloxysym (Paket) oder ein Ordner (für den .ewl-Ordner).".into());
        }
        if to.extension().is_some_and(|e| e.eq_ignore_ascii_case(PACKAGE_EXT)) && to.exists() {
            return Err(format!("{} gibt es schon: einen anderen Namen wählen.", to.display()));
        }
        let opt = |k: &str| Some(k.trim().to_ascii_uppercase()).filter(|s| !s.is_empty());
        let scope = ExportScope { library: root.display().to_string(), sector: opt(&input.sector), group: opt(&input.group), symbol: opt(&input.symbol) };
        let r = io::export_symbols(&scope, to)?;
        Ok((json!({ "ok": true, "path": r.path, "symbols": r.symbols, "message": r.message }), r.message))
    }
}

impl Document {
    /// `list_symbol_libraries`.
    pub(crate) fn ai_list_libraries(&mut self) -> (Value, String) {
        let tree = symtree::tree(&mut self.book);
        let list = crate::base::symlibs::list(&mut self.book);
        let libs: Vec<Value> = list
            .libs
            .iter()
            .map(|r| {
                let sectors: Vec<Value> = tree
                    .libs
                    .iter()
                    .find(|l| l.path == r.path)
                    .map(|l| l.sectors.iter().map(|s| json!({ "code": s.code, "name": s.name, "groups": s.groups.iter().map(|g| json!({ "code": g.code, "name": g.name, "count": g.syms.len() })).collect::<Vec<_>>() })).collect())
                    .unwrap_or_default();
                json!({ "name": r.name, "folder": r.default_name, "path": r.path, "count": r.count, "off": r.off, "own": r.own, "hidden_duplicates": r.shadowed, "principle_symbols": r.principle, "writable": r.writable, "sectors": sectors })
            })
            .collect();
        let n = libs.len();
        (
            json!({ "libraries": libs, "note": "Reihenfolge = Rangfolge in der Suche. off: der Nutzer hat die Bibliothek ausgeschaltet, ihre Symbole werden nicht angeboten (Kennungen gelten weiter). hidden_duplicates: fremde Symbole, die eine eigene Bibliothek in eigener Fassung hat; search_symbols liefert das eigene. principle_symbols: so viele gehören ins Prinzipschema (Fachgebiet der Bibliothek). Symbol-Kennung = Sektor + Gruppe + Nummer (z. B. FE + K + 001). Einlesen nur in beschreibbare Bibliotheken oder eine neue im Firmenordner." }),
            format!("Bibliotheken gelesen ({n})"),
        )
    }
}
