//! Symbole ein- und ausgeben als Werkzeuge der KI (Plan `docs/symbolbibliothek-plan.md`, S7). Dieselbe Logik wie das
//! Fenster „Symbole einlesen“ und das Kontextmenü des Explorers (`crate::symbol_io`); hier nur Eingabe und Antwort.
//!
//! - `list_symbol_libraries`: alle geladenen Bibliotheken in ihrer Reihenfolge mit Name, Ordner, Sektoren, Gruppen, Zahl,
//!   ein/aus, ausgeblendeten Doppeln und ob sie beschreibbar sind (`crate::symlibs`).
//! - `preview_symbol_import`: was ein Einlesen täte (Zielkennungen, Konflikte), schreibt nichts.
//! - `import_symbols`: liest ein Paket, einen `.ewl`-Ordner, eine `.ews` oder die Symbole des offenen Projekts ein.
//!   Ersetzt wird nur, was in `replace` steht; sonst bekommt ein Symbol mit besetzter Kennung die nächste freie Nummer,
//!   und gleiche Symbole werden übersprungen.
//! - `export_symbols`: gibt eine Bibliothek, einen Sektor, eine Gruppe oder ein Symbol als Paket oder `.ewl`-Ordner aus,
//!   überschreibt nie.
//!
//! Bibliotheken sind keine Blätter: Einlesen ist kein Vorschlag zum Übernehmen, es schreibt gleich. Darum ersetzt das
//! Werkzeug nie ungefragt.

use crate::base::symtree;
use crate::symbol_io::{self as io, ExportScope, ImportAction, ImportChoice, ImportSource, ImportTarget, PACKAGE_EXT};
use crate::workspace::Workspace;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Die Werkzeuge dieses Moduls; die ersten beiden lesen nur.
pub(crate) const SYMBOL_TOOLS: [&str; 4] = ["list_symbol_libraries", "preview_symbol_import", "import_symbols", "export_symbols"];

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    input.get(key).and_then(|v| v.as_str()).map(str::trim).unwrap_or("")
}

fn ids(input: &Value, key: &str) -> Vec<String> {
    input.get(key).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str()).map(|s| s.trim().to_ascii_uppercase()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

fn lib_name(p: &Path) -> String {
    p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// Ordner einer geladenen Bibliothek nach Name („Firma Elektro“, auch mit `.ewl`) oder Ordner.
fn loaded(w: &Workspace, name: &str) -> Option<PathBuf> {
    let n = name.trim().trim_end_matches(".ewl").trim_end_matches(".EWL");
    w.book.libraries().iter().map(|l| l.root.clone()).find(|r| lib_name(r).eq_ignore_ascii_case(n) || crate::edit::symbol_edit::same_path(r, Path::new(name.trim())))
}

fn source_of(input: &Value) -> Result<ImportSource, String> {
    match text(input, "source") {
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

fn target_of(w: &Workspace, input: &Value) -> ImportTarget {
    let lib = text(input, "library");
    let library = match loaded(w, lib) {
        Some(p) if !lib.is_empty() => p.display().to_string(),
        _ => lib.to_string(),
    };
    ImportTarget { library, group: text(input, "group").to_ascii_uppercase(), group_name: text(input, "group_name").to_string() }
}

/// Die Wahl je Symbol aus `only`, `replace` und `skip` (Kennungen der Quelle).
fn choices_of(input: &Value, all: &[String]) -> Result<Vec<ImportChoice>, String> {
    let only = ids(input, "only");
    let replace = ids(input, "replace");
    let skip = ids(input, "skip");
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
    /// Werkzeuge der KI für Symbolbibliotheken (siehe Modulkopf).
    /// `search_symbols`: dieselbe Suche wie Explorer und Einfg (`SymbolBook::find_symbols`), mit Firmenordner,
    /// Begleitdatei und Zählung; Symbole der Blattart des Auftrags zuerst.
    pub(crate) fn ai_search_symbols(&mut self, si: usize, input: &Value) -> Result<(Value, String), String> {
        let q = text(input, "query").to_string();
        if q.is_empty() {
            return Err("Parameter 'query' fehlt oder ist leer".into());
        }
        if self.book.index().is_empty() {
            return Err("Keine Symbolbibliothek geladen (Datei > Symbolbibliothek hinzufügen)".into());
        }
        let page = self.ai.sessions[si].ctx_page;
        let principle = self.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false);
        let idx = self.book.index();
        let found = self.book.find_symbols(&q, Some(principle), 20);
        let mut hits: Vec<Value> = Vec::new();
        for h in &found {
            let Some(s) = idx.iter().find(|s| s.id == h.id) else { continue };
            // Familie: die übrigen Varianten mit Kennung (Schütz -10/-01/-11)
            let fam = self.book.family(&h.id);
            let variants: Vec<(String, String)> = h.variants.iter().map(|v| (v.id.clone(), v.label.clone())).collect();
            hits.push(msproject::agent_tools::sym_hit_json(s, &h.fach, h.own, fam.as_ref(), &variants));
        }
        let n = hits.len();
        Ok((json!(hits), format!("Symbole gesucht: „{}“ ({n})", q.to_lowercase())))
    }

    pub(crate) fn ai_symbol_tool(&mut self, name: &str, input: &Value) -> Result<(Value, String), String> {
        match name {
            "list_symbol_libraries" => Ok(self.ai_list_libraries()),
            "preview_symbol_import" => {
                let (source, target) = (source_of(input)?, target_of(self, input));
                let plan = io::import_preview(self, &source, &target)?;
                let all: Vec<String> = plan.rows.iter().map(|r| r.id.clone()).collect();
                let choices = choices_of(input, &all)?;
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
            "import_symbols" => {
                let (source, target) = (source_of(input)?, target_of(self, input));
                let plan = io::import_preview(self, &source, &target)?;
                let all: Vec<String> = plan.rows.iter().map(|r| r.id.clone()).collect();
                let choices = choices_of(input, &all)?;
                let r = io::import_apply(self, &source, &target, &choices)?;
                let written: Vec<Value> = r.written.iter().map(|(a, b)| json!({ "from": a, "id": b })).collect();
                Ok((json!({ "ok": true, "library": r.library, "written": written, "skipped": r.skipped, "message": r.message }), r.message))
            }
            "export_symbols" => {
                let lib = text(input, "library");
                let root = loaded(self, lib).or_else(|| Some(PathBuf::from(lib)).filter(|p| p.is_absolute() && p.join("_index.txt").is_file())).ok_or_else(|| {
                    let names: Vec<String> = self.book.libraries().iter().map(|l| lib_name(&l.root)).collect();
                    format!("Die Bibliothek „{lib}“ ist nicht geladen. Geladen sind: {}.", names.join(", "))
                })?;
                let to = text(input, "to");
                let to = Path::new(to);
                if !to.is_absolute() {
                    return Err("Parameter 'to': ganzer Pfad, auf .kloxysym (Paket) oder ein Ordner (für den .ewl-Ordner).".into());
                }
                if to.extension().is_some_and(|e| e.eq_ignore_ascii_case(PACKAGE_EXT)) && to.exists() {
                    return Err(format!("{} gibt es schon: einen anderen Namen wählen.", to.display()));
                }
                let opt = |k: &str| Some(text(input, k).to_ascii_uppercase()).filter(|s| !s.is_empty());
                let scope = ExportScope { library: root.display().to_string(), sector: opt("sector"), group: opt("group"), symbol: opt("symbol") };
                let r = io::export_symbols(&scope, to)?;
                Ok((json!({ "ok": true, "path": r.path, "symbols": r.symbols, "message": r.message }), r.message))
            }
            _ => Err(format!("Unbekanntes Werkzeug {name}")),
        }
    }

    fn ai_list_libraries(&mut self) -> (Value, String) {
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
