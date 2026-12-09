//! Bibliotheken verwalten (Einstellungen › Bibliotheken): alle geladenen
//! Bibliotheken in ihrer Reihenfolge mit Name, ein/aus, Zahl der Symbole und der ausgeblendeten Doppel; Reihenfolge,
//! Namen und ein/aus setzen; einen Bibliotheksordner hinzufügen oder wieder entfernen. Die Regeln stehen in
//! `kxsdk::symbols::libs`, das Symbolbuch wendet sie an (Suche, Explorer, KI, Nachschlagen).
//!
//! Gespeichert wird in den Einstellungen (`symbols.libraries`, `symbols.show_duplicates`, `paths.libraries`), sobald sie
//! in Gebrauch sind; für die Sitzung gilt die Wahl sofort.

use super::symbols::{is_own_library, library_label, library_paths, SymbolBook};
use crate::workspace::{Document, Workspace};
use kxsdk::symbols::libs::{key_of, LibPref};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Eine Bibliothek in der Liste.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LibRow {
    /// Schlüssel der Einstellung (Ordnername klein)
    pub key: String,
    /// Name, der gilt (eigener Name, sonst `default_name`)
    pub name: String,
    /// Name ohne eigene Wahl (Ordnername, die mitgelieferte: «Grundsymbole»)
    pub default_name: String,
    pub path: String,
    /// eigene Bibliothek (Firmenordner oder «Firma …»)
    pub own: bool,
    /// in den Einstellungen hinzugefügter Ordner: lässt sich wieder entfernen
    pub added: bool,
    /// nicht angeboten
    pub off: bool,
    /// Fachgebiet (Elektro, Prinzip; `auto`: am Namen der Gruppe erkannt)
    pub field: kxsdk::symbols::groups::Field,
    /// davon Prinzip-Symbole (nach dem Fachgebiet)
    pub principle: usize,
    /// Zahl der Symbole
    pub count: usize,
    /// so viele Symbole sind ausgeblendet, weil eine eigene Bibliothek sie in eigener Fassung hat
    pub shadowed: usize,
    /// beschreibbar (Symbol-Editor, Einlesen)
    pub writable: bool,
}

/// Alle Bibliotheken in ihrer Reihenfolge.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LibList {
    pub libs: Vec<LibRow>,
    /// fremde Symbole mit eigener Fassung trotzdem anbieten
    pub show_duplicates: bool,
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Die Bibliotheken des Symbolbuchs in ihrer Reihenfolge.
pub fn list(book: &mut SymbolBook) -> LibList {
    let idx = book.index();
    let prep = book.prepared();
    let arranged = book.arranged();
    let added: Vec<PathBuf> = crate::base::settings::libraries();
    let mut count = vec![0usize; book.libraries().len()];
    let mut shadowed = vec![0usize; book.libraries().len()];
    let mut principle = vec![0usize; book.libraries().len()];
    for (s, p) in idx.iter().zip(prep.iter()) {
        if let Some(l) = book.library_of(&s.path) {
            count[l] += 1;
            principle[l] += usize::from(p.principle);
            shadowed[l] += usize::from(p.shadowed_by.is_some());
        }
    }
    let mut rows: Vec<(usize, LibRow)> = book
        .libraries()
        .iter()
        .zip(&arranged)
        .enumerate()
        .map(|(i, (l, a))| {
            (
                a.rank,
                LibRow {
                    key: key_of(&l.root),
                    name: a.name.clone(),
                    default_name: library_label(&l.root),
                    path: l.root.display().to_string(),
                    own: is_own_library(&l.root),
                    added: added.iter().any(|p| same_path(p, &l.root)),
                    off: a.off,
                    field: a.field,
                    principle: principle[i],
                    count: count[i],
                    shadowed: shadowed[i],
                    writable: crate::edit::symbol_io::is_writable(&l.root),
                },
            )
        })
        .collect();
    rows.sort_by_key(|(rank, _)| *rank);
    LibList { libs: rows.into_iter().map(|(_, r)| r).collect(), show_duplicates: book.library_prefs().1 }
}

/// Einstellung säubern: Schlüssel klein und ohne Leerzeichen am Rand, jeder nur einmal, Namen getrimmt.
fn clean(prefs: Vec<LibPref>) -> Vec<LibPref> {
    let mut out: Vec<LibPref> = Vec::new();
    for p in prefs {
        let key = p.key.trim().to_lowercase();
        if !key.is_empty() && !out.iter().any(|o| o.key == key) {
            out.push(LibPref { key, name: p.name.trim().to_string(), off: p.off, field: p.field });
        }
    }
    out
}

/// Reihenfolge (die Liste), Namen und ein/aus der Bibliotheken setzen, dazu ob fremde Symbole mit eigener Fassung
/// angeboten werden. Gilt sofort für Suche, Explorer und KI.
pub fn set(w: &mut Workspace, prefs: Vec<LibPref>, show_duplicates: bool) -> Result<LibList, String> {
    let prefs = clean(prefs);
    let mut err = None;
    if crate::base::settings::started() {
        let patch = serde_json::json!({ "symbols": { "libraries": prefs, "show_duplicates": show_duplicates } });
        err = crate::base::settings::update(&patch).err();
    }
    w.doc.book.set_library_prefs(prefs, show_duplicates);
    match err {
        Some(e) => Err(e),
        None => Ok(list(&mut w.doc.book)),
    }
}

/// Einen Bibliotheksordner (`….ewl` mit `_index.txt`) hinzufügen: er bleibt in den Einstellungen und wird sofort geladen.
pub fn add(w: &mut Workspace, dir: &Path) -> Result<LibList, String> {
    if !dir.join("_index.txt").is_file() {
        return Err(format!("{} ist keine Symbolbibliothek (Ordner .ewl mit _index.txt).", dir.display()));
    }
    if w.doc.book.libraries().iter().any(|l| same_path(&l.root, dir)) {
        return Err(format!("Die Bibliothek «{}» ist schon geladen.", library_label(dir)));
    }
    if crate::base::settings::started() {
        let mut libs: Vec<String> = crate::base::settings::with(|s| s.paths.libraries.clone());
        libs.push(dir.display().to_string());
        crate::base::settings::update(&serde_json::json!({ "paths": { "libraries": libs } }))?;
    }
    let mut paths = library_paths();
    if !paths.iter().any(|p| same_path(p, dir)) {
        paths.push(dir.to_path_buf());
    }
    w.doc.reload_libraries(&paths);
    Ok(list(&mut w.doc.book))
}

/// Einen hinzugefügten Bibliotheksordner wieder entfernen (Bibliotheken im Firmenordner und die Grundsymbole lassen sich
/// nur ausschalten). Gesetzte Symbole daraus zeichnet das Projekt weiter aus seiner eigenen Kopie.
pub fn remove(w: &mut Workspace, dir: &Path) -> Result<LibList, String> {
    let added: Vec<String> = crate::base::settings::with(|s| s.paths.libraries.clone());
    let keep: Vec<String> = added.iter().filter(|p| !same_path(Path::new(p), dir)).cloned().collect();
    let loaded = w.doc.book.libraries().iter().any(|l| same_path(&l.root, dir));
    if keep.len() == added.len() && !loaded {
        return Err(format!("Die Bibliothek «{}» ist nicht geladen.", library_label(dir)));
    }
    if keep.len() == added.len() {
        return Err(format!("Die Bibliothek «{}» ist nicht hinzugefügt worden: ausschalten statt entfernen.", library_label(dir)));
    }
    if crate::base::settings::started() {
        crate::base::settings::update(&serde_json::json!({ "paths": { "libraries": keep } }))?;
    }
    let paths: Vec<PathBuf> = library_paths().into_iter().filter(|p| !same_path(p, dir)).collect();
    w.doc.reload_libraries(&paths);
    Ok(list(&mut w.doc.book))
}

impl Document {
    /// Bibliotheken neu laden (Zuletzt, Zählung, Rollen und Einstellung der Bibliotheken bleiben); die Sitzung sucht
    /// Symbole (Kontaktplätze, Klemmen der Übersicht) in denselben Bibliotheken.
    pub fn reload_libraries(&mut self, paths: &[PathBuf]) {
        self.book.reload(paths);
        let libs: Vec<kxewf::library::Library> = self.book.libraries().to_vec();
        if let Some(s) = self.session.as_mut() {
            s.symbol_lookup = Some(std::sync::Arc::new(move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|p| kxewf::library::SymbolFile::load(&p).ok())));
        }
    }
}
