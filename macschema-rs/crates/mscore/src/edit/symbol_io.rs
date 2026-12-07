//! Symbole ein- und ausgeben (Plan `docs/symbolbibliothek-plan.md`, S7).
//!
//! * **Ausgeben**: eine Bibliothek, ein Sektor, eine Gruppe oder ein Symbol als Paket `.kloxysym` (ZIP mit dem
//!   `.ewl`-Ordner samt `_index.txt`, dazu `_kloxy.json` mit Herkunft, Anschlüssen und Prüfsummen) oder als
//!   `.ewl`-Ordner, den EWF so liest.
//! * **Einlesen**: ein Paket, ein `.ewl`-Ordner (die Bibliothek eines Kunden), eine einzelne `.ews` oder die Symbole,
//!   die im offenen Projekt stecken (`Ext` der Blätter: für Kundenschemas ohne Bibliothek). Erst die Vorschau mit
//!   Konflikten (gleiche Kennung: neue Nummer, ersetzen, überspringen), dann schreiben. Ziel: eine neue Bibliothek im
//!   Firmenordner (Kennungen bleiben, so finden Projekte ihre Symbole wieder) oder eine Gruppe einer Firmenbibliothek.
//! * **Zeichnung**: DXF und SVG als Formen für die Zeichenfläche des Symbol-Editors.
//!
//! Die Dateien liest und schreibt `msformat::symio` und `msformat::drawimport`; hier liegen Auswahl, Ziel und Regeln.

use crate::docs::projdata::company_dir;
use crate::edit::symbol_draw::DrawShape;
use crate::edit::symbol_edit::{refresh_library, same_path, valid_group};
use crate::workspace::Workspace;
use msformat::drawimport::{self, Prim};
use msformat::library::{Library, SymbolFile};
use msformat::symio;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Endung der Symbolpakete.
pub const PACKAGE_EXT: &str = "kloxysym";
const MANIFEST: &str = "_kloxy.json";

// ------------------------------------------------------------------ Ausgeben

/// Was ausgegeben wird: eine Bibliothek, darin optional ein Sektor, eine Gruppe oder ein Symbol.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ExportScope {
    /// Ordner der Bibliothek (`…/Firma Elektro.ewl`)
    pub library: String,
    pub sector: Option<String>,
    pub group: Option<String>,
    /// Kennung eines Symbols (`FEK001`)
    pub symbol: Option<String>,
}

/// Ein Symbol im Paket (`_kloxy.json`).
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct PackedSymbol {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Pfad im Paket (`Firma Elektro.ewl/FE/K/001.ews`)
    pub file: String,
    /// CRC-32 der Datei (hex)
    pub crc: String,
    /// Anschlüsse: Name und Punkt relativ zum Einfügepunkt
    pub pins: Vec<(String, [f64; 2])>,
}

/// Inhaltsverzeichnis eines Pakets.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct PackageManifest {
    pub format: String,
    pub version: u32,
    /// Name der Bibliothek, aus der die Symbole kommen
    pub library: String,
    pub program: String,
    pub symbols: Vec<PackedSymbol>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ExportResult {
    pub path: String,
    pub symbols: usize,
    pub message: String,
}

/// Ein Symbol einer Bibliothek mit seinem Platz.
struct Placed {
    sector: (String, String),
    group: (String, String),
    item: String,
    path: PathBuf,
}

fn lib_name(root: &Path) -> String {
    root.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Symbole".into())
}

fn select(lib: &Library, scope: &ExportScope) -> Vec<Placed> {
    let mut out = Vec::new();
    for s in &lib.sectors {
        if scope.sector.as_deref().is_some_and(|x| x != s.code) {
            continue;
        }
        for g in &s.groups {
            if scope.group.as_deref().is_some_and(|x| x != g.code) {
                continue;
            }
            for item in &g.items {
                let id = format!("{}{}{item}", s.code, g.code);
                if scope.symbol.as_deref().is_some_and(|x| !x.trim().eq_ignore_ascii_case(&id)) {
                    continue;
                }
                out.push(Placed { sector: (s.code.clone(), s.name.clone()), group: (g.code.clone(), g.name.clone()), item: item.clone(), path: lib.path_of(&s.code, &g.code, item) });
            }
        }
    }
    out
}

fn index_text(head: &str, rows: &[String]) -> Vec<u8> {
    format!("{head} {}\n{}END\nEOF\n", rows.len(), rows.iter().map(|r| format!("{r}\n")).collect::<String>()).into_bytes()
}

/// Die Dateien eines `.ewl`-Ordners mit den gewählten Symbolen (Pfade relativ, `/`), dazu das Inhaltsverzeichnis.
/// Dateien (Pfad im Paket, Inhalt).
type Files = Vec<(String, Vec<u8>)>;

fn library_files(name: &str, picked: &[Placed]) -> Result<(Files, Vec<PackedSymbol>), String> {
    let base = format!("{name}.ewl");
    let mut files = Vec::new();
    let mut packed = Vec::new();
    let mut sectors: Vec<(String, String)> = Vec::new();
    let mut groups: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut items: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for p in picked {
        let bytes = std::fs::read(&p.path).map_err(|e| format!("{} nicht lesbar: {e}", p.path.display()))?;
        let sym = SymbolFile::parse(&bytes).map_err(|e| format!("{}: {e}", p.path.display()))?;
        let file = format!("{base}/{}/{}/{}.ews", p.sector.0, p.group.0, p.item);
        packed.push(PackedSymbol {
            id: format!("{}{}{}", p.sector.0, p.group.0, p.item),
            name: sym.name(),
            kind: sym.kind(),
            file: file.clone(),
            crc: format!("{:08x}", mscatalog::zip::crc32(&bytes)),
            pins: sym.pins(),
        });
        files.push((file, bytes));
        if !sectors.iter().any(|s| s.0 == p.sector.0) {
            sectors.push(p.sector.clone());
        }
        let gs = groups.entry(p.sector.0.clone()).or_default();
        if !gs.iter().any(|g| g.0 == p.group.0) {
            gs.push(p.group.clone());
        }
        items.entry((p.sector.0.clone(), p.group.0.clone())).or_default().push(p.item.clone());
    }
    files.push((format!("{base}/_index.txt"), index_text("SECTORS", &sectors.iter().map(|s| format!("name {} {}", s.0, s.1)).collect::<Vec<_>>())));
    for (s, gs) in &groups {
        files.push((format!("{base}/{s}/_index.txt"), index_text("GROUPS", &gs.iter().map(|g| format!("name {} {}", g.0, g.1)).collect::<Vec<_>>())));
    }
    for ((s, g), its) in &items {
        files.push((format!("{base}/{s}/{g}/_index.txt"), index_text("SYMBOLS", &its.iter().map(|i| format!("item {i}")).collect::<Vec<_>>())));
    }
    Ok((files, packed))
}

/// Gibt Symbole aus: nach `to` als Paket (Endung `.kloxysym`), sonst als `.ewl`-Ordner (`to` selbst, wenn es auf
/// `.ewl` endet, sonst `to/<Bibliothek>.ewl`). Ein bestehender Bibliotheksordner wird nicht überschrieben.
pub fn export_symbols(scope: &ExportScope, to: &Path) -> Result<ExportResult, String> {
    let root = PathBuf::from(scope.library.trim());
    if !root.join("_index.txt").is_file() && !root.is_dir() {
        return Err(format!("Die Bibliothek {} gibt es nicht.", root.display()));
    }
    let lib = Library::open(&root);
    let picked = select(&lib, scope);
    if picked.is_empty() {
        return Err("Keine Symbole gewählt.".into());
    }
    let name = lib_name(&root);
    let (files, packed) = library_files(&name, &picked)?;
    let n = packed.len();
    let package = to.extension().is_some_and(|e| e.eq_ignore_ascii_case(PACKAGE_EXT));
    let path = if package {
        let manifest = PackageManifest { format: "kloxysym".into(), version: 1, library: name.clone(), program: "kloxy.ai".into(), symbols: packed };
        let mut all = vec![(MANIFEST.to_string(), serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?)];
        all.extend(files);
        if let Some(d) = to.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(d).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", d.display()))?;
        }
        msformat::doc::write_atomic(to, &mscatalog::zip::write(&all)).map_err(|e| format!("{} nicht schreibbar: {e}", to.display()))?;
        to.to_path_buf()
    } else {
        let dest = if to.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewl")) { to.to_path_buf() } else { to.join(format!("{name}.ewl")) };
        if dest.join("_index.txt").exists() {
            return Err(format!("Die Bibliothek {} gibt es schon: einen anderen Ordner wählen.", dest.display()));
        }
        for (rel, bytes) in &files {
            let rel = rel.split_once('/').map(|x| x.1).unwrap_or(rel);
            let p = dest.join(rel);
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", d.display()))?;
            }
            std::fs::write(&p, bytes).map_err(|e| format!("{} nicht schreibbar: {e}", p.display()))?;
        }
        dest
    };
    let what = if n == 1 { "1 Symbol".to_string() } else { format!("{n} Symbole") };
    Ok(ExportResult { message: format!("{what} aus {name} nach {} ausgegeben.", path.display()), path: path.display().to_string(), symbols: n })
}

// ------------------------------------------------------------------ Einlesen

/// Woher die Symbole kommen.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ImportSource {
    /// Paket `.kloxysym`, Ordner `.ewl` oder Symboldatei `.ews`
    Datei { path: String },
    /// die Zeichnungen der Geräte im offenen Projekt
    Projekt,
}

/// Wohin: eine Bibliothek (gibt es sie nicht, wird sie angelegt), optional eine Gruppe darin.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ImportTarget {
    /// Ordner der Bibliothek; nur ein Name: `<Firma>/Symbole/<Name>.ewl`; leer: neue Bibliothek mit dem Namen der Quelle
    pub library: String,
    /// Gruppe (Code) der Zielbibliothek; leer: die Gruppen der Quelle
    pub group: String,
    pub group_name: String,
}

/// Was mit einem Symbol geschieht.
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImportAction {
    /// übernehmen: mit der eigenen Kennung, wenn sie frei ist, sonst mit der nächsten freien Nummer
    Neu,
    /// das Symbol mit der gleichen Kennung ersetzen
    Ersetzen,
    Ueberspringen,
}

/// Eine Zeile der Vorschau.
#[derive(Serialize, Clone, Debug)]
pub struct ImportRow {
    /// Kennung in der Quelle
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Kennung im Ziel bei der gewählten Handlung (leer: übersprungen)
    pub target_id: String,
    /// Im Ziel gibt es die Kennung schon
    pub conflict: bool,
    /// … und das Symbol dort ist gleich
    pub same: bool,
    /// Das Symbol liegt schon in einer geladenen Bibliothek (Projekt-Symbole)
    pub known: bool,
    pub action: ImportAction,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImportPlan {
    pub rows: Vec<ImportRow>,
    /// Zielbibliothek (Ordner)
    pub library: String,
    pub library_name: String,
    /// Die Zielbibliothek wird neu angelegt
    pub new_library: bool,
    /// Sektor im Ziel (Code, Name)
    pub sector: (String, String),
    /// Dateien der Quelle, die keine lesbaren Symbole sind
    pub unreadable: Vec<String>,
}

/// Eine Wahl in der Vorschau: Kennung der Quelle und Handlung.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct ImportChoice {
    pub id: String,
    pub action: ImportAction,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImportResult {
    pub library: String,
    /// (Kennung der Quelle, Kennung im Ziel)
    pub written: Vec<(String, String)>,
    pub skipped: usize,
    pub message: String,
}

/// Ein Symbol der Quelle.
struct Incoming {
    id: String,
    name: String,
    kind: String,
    sector: (String, String),
    group: (String, String),
    /// Nummer in der Gruppe; leer: die nächste freie
    item: String,
    bytes: Vec<u8>,
}

/// Inhalt einer Quelle: Name (für eine neue Bibliothek), Symbole, unlesbare Dateien.
struct Source {
    name: String,
    symbols: Vec<Incoming>,
    unreadable: Vec<String>,
}

fn code_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 8 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn index_rows(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("name "))
        .map(|n| n.split_once(' ').map(|(c, n)| (c.to_string(), n.trim().to_string())).unwrap_or((n.trim().to_string(), String::new())))
        .filter(|(c, _)| !c.is_empty())
        .collect()
}

fn incoming(bytes: Vec<u8>, sector: (String, String), group: (String, String), item: String) -> Result<Incoming, String> {
    let sym = SymbolFile::parse(&bytes).map_err(|e| e.to_string())?;
    let id = if item.is_empty() { sym.id() } else { format!("{}{}{item}", sector.0, group.0) };
    Ok(Incoming { id, name: sym.name(), kind: sym.kind(), sector, group, item, bytes })
}

/// `ETM017` → (`ET`, `M`, `017`), wenn die Kennung so aussieht (Sektor zwei Zeichen, Nummer drei Ziffern).
fn split_symbol_id(id: &str) -> Option<(String, String, String)> {
    let id = id.trim();
    if !id.is_ascii() || id.len() < 6 {
        return None;
    }
    let (sec, rest) = id.split_at(2);
    let (grp, item) = rest.split_at(rest.len() - 3);
    (code_ok(sec) && valid_group(grp) && item.chars().all(|c| c.is_ascii_digit())).then(|| (sec.to_string(), grp.to_string(), item.to_string()))
}

fn read_package(path: &Path) -> Result<Source, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{} nicht lesbar: {e}", path.display()))?;
    let zip = mscatalog::zip::Archive::open(&bytes, "kein Symbolpaket (.kloxysym)")?;
    let names: Vec<String> = zip.names().map(String::from).collect();
    let manifest: Option<PackageManifest> = zip.bytes(MANIFEST)?.and_then(|b| serde_json::from_slice(&b).ok());
    let mut src = Source { name: manifest.as_ref().map(|m| m.library.clone()).unwrap_or_default(), symbols: Vec::new(), unreadable: Vec::new() };
    let mut sector_names: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut group_names: BTreeMap<(String, String, String), String> = BTreeMap::new();
    for n in names.iter().filter(|n| n.ends_with("/_index.txt")) {
        let parts: Vec<&str> = n.split('/').collect();
        let text = zip.text(n)?.unwrap_or_default();
        match parts.as_slice() {
            [lib, "_index.txt"] => {
                for (c, name) in index_rows(&text) {
                    sector_names.insert((lib.to_string(), c), name);
                }
            }
            [lib, sec, "_index.txt"] => {
                for (c, name) in index_rows(&text) {
                    group_names.insert((lib.to_string(), sec.to_string(), c), name);
                }
            }
            _ => {}
        }
    }
    for n in names.iter().filter(|n| n.to_ascii_lowercase().ends_with(".ews")) {
        let parts: Vec<&str> = n.split('/').collect();
        let [lib, sec, grp, file] = parts.as_slice() else {
            src.unreadable.push(n.clone());
            continue;
        };
        let item = &file[..file.len() - 4];
        if !lib.to_ascii_lowercase().ends_with(".ewl") || !code_ok(sec) || !valid_group(grp) || !code_ok(item) {
            src.unreadable.push(n.clone());
            continue;
        }
        if src.name.is_empty() {
            src.name = lib[..lib.len() - 4].to_string();
        }
        let data = zip.bytes(n)?.unwrap_or_default();
        if let Some(p) = manifest.as_ref().and_then(|m| m.symbols.iter().find(|s| s.file == *n)) {
            if p.crc != format!("{:08x}", mscatalog::zip::crc32(&data)) {
                src.unreadable.push(format!("{n} (Prüfsumme falsch)"));
                continue;
            }
        }
        let sector = (sec.to_string(), sector_names.get(&(lib.to_string(), sec.to_string())).cloned().unwrap_or_default());
        let group = (grp.to_string(), group_names.get(&(lib.to_string(), sec.to_string(), grp.to_string())).cloned().unwrap_or_default());
        match incoming(data, sector, group, item.to_string()) {
            Ok(i) => src.symbols.push(i),
            Err(_) => src.unreadable.push(n.clone()),
        }
    }
    Ok(src)
}

fn read_folder(root: &Path) -> Source {
    let lib = Library::open(root);
    let mut src = Source { name: lib_name(root), symbols: Vec::new(), unreadable: Vec::new() };
    for p in select(&lib, &ExportScope::default()) {
        match std::fs::read(&p.path).map_err(|e| e.to_string()).and_then(|b| incoming(b, p.sector.clone(), p.group.clone(), p.item.clone())) {
            Ok(i) => src.symbols.push(i),
            Err(_) => src.unreadable.push(p.path.display().to_string()),
        }
    }
    src
}

fn read_symbol_file(path: &Path) -> Result<Source, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{} nicht lesbar: {e}", path.display()))?;
    let sym = SymbolFile::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let (sector, group, item) = split_symbol_id(&sym.id()).unwrap_or(("SY".into(), "I".into(), String::new()));
    let mut i = incoming(bytes, (sector, String::new()), (group.clone(), group), item)?;
    if i.id.is_empty() {
        i.id = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    }
    Ok(Source { name: "Import".into(), symbols: vec![i], unreadable: vec![] })
}

/// Die Symbole, die im offenen Projekt stecken: je Bibliotheks-Kennung die Zeichnung des ersten Geräts.
fn read_project(w: &mut Workspace) -> Result<Source, String> {
    let pages = crate::out::all_pages(w);
    let name = w.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Projekt".into());
    let s = w.session.as_mut().ok_or("Kein Projekt offen.")?;
    let mut seen: BTreeMap<String, Incoming> = BTreeMap::new();
    let mut unreadable = Vec::new();
    for page in pages {
        if s.ensure_loaded(page).is_err() {
            continue;
        }
        let Some(m) = s.model(page) else { continue };
        let Some(doc) = s.doc(page) else { continue };
        for d in &m.devices {
            let Some((id, _)) = d.ext.and_then(|n| symio::ext_symbol(doc, n)) else { continue };
            if seen.contains_key(&id) {
                continue;
            }
            let Some(bytes) = symio::symbol_from_device(doc, d) else {
                if !unreadable.contains(&id) {
                    unreadable.push(id);
                }
                continue;
            };
            let (sec, grp, item) = split_symbol_id(&id).unwrap_or(("SY".into(), "I".into(), String::new()));
            if let Ok(mut i) = incoming(bytes, (sec, String::new()), (grp.clone(), String::new()), item) {
                i.id = id.clone();
                seen.insert(id, i);
            }
        }
    }
    Ok(Source { name: format!("{name} Symbole"), symbols: seen.into_values().collect(), unreadable })
}

fn read_source(w: &mut Workspace, source: &ImportSource) -> Result<Source, String> {
    match source {
        ImportSource::Projekt => read_project(w),
        ImportSource::Datei { path } => {
            let p = PathBuf::from(path.trim());
            if p.is_dir() {
                if !p.join("_index.txt").is_file() && !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewl")) {
                    return Err(format!("{} ist kein Bibliotheksordner (.ewl).", p.display()));
                }
                Ok(read_folder(&p))
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(PACKAGE_EXT) || e.eq_ignore_ascii_case("zip")) {
                read_package(&p)
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ews")) {
                read_symbol_file(&p)
            } else {
                Err(format!("{}: Symbolpaket (.kloxysym), Bibliotheksordner (.ewl) oder Symbol (.ews) wählen.", p.display()))
            }
        }
    }
}

/// Grundbibliotheken (nicht im Firmenordner) sind nur lesbar.
/// Darf hierhin eingelesen werden? Grundbibliotheken ausserhalb von `<Firma>/Symbole` sind nur lesbar.
pub fn is_writable(root: &Path) -> bool {
    writable(root).is_ok()
}

fn writable(root: &Path) -> Result<(), String> {
    if !root.join("_index.txt").is_file() {
        return Ok(());
    }
    let symbols = company_dir().join("Symbole");
    let inside = match (root.canonicalize(), symbols.canonicalize()) {
        (Ok(r), Ok(s)) => r.starts_with(s),
        _ => root.starts_with(&symbols),
    };
    let base = crate::base::symbols::library_paths().iter().any(|p| same_path(p, root));
    if base && !inside {
        return Err(format!("{} ist eine Grundbibliothek und nur lesbar: eine Firmenbibliothek oder eine neue wählen.", root.display()));
    }
    Ok(())
}

/// Ziel einer Quelle: Ordner, Name, neu?, Sektor.
fn target_of(target: &ImportTarget, src: &Source) -> Result<(PathBuf, bool, (String, String)), String> {
    let root = match target.library.trim() {
        "" => {
            let base: String = src.name.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
            let base = if base.trim().is_empty() { "Import".to_string() } else { base.trim().to_string() };
            let dir = company_dir().join("Symbole");
            // eine neue Bibliothek: nie in eine bestehende mischen
            (1..).map(|k| if k == 1 { dir.join(format!("{base}.ewl")) } else { dir.join(format!("{base} {k}.ewl")) }).find(|p| !p.exists()).unwrap_or_else(|| dir.join(format!("{base}.ewl")))
        }
        l if !l.contains(['/', '\\']) => {
            let l = l.strip_suffix(".ewl").unwrap_or(l).trim();
            if l.is_empty() || l.contains([':', '*', '?', '"', '<', '>', '|']) || l.starts_with('.') {
                return Err(format!("„{l}“ taugt nicht als Name einer Bibliothek."));
            }
            company_dir().join("Symbole").join(format!("{l}.ewl"))
        }
        l => PathBuf::from(l),
    };
    writable(&root)?;
    let new = !root.join("_index.txt").is_file();
    let first = src.symbols.first().map(|s| s.sector.clone()).unwrap_or(("SY".into(), String::new()));
    let sector = if new {
        (first.0.clone(), if first.1.is_empty() { src.name.clone() } else { first.1.clone() })
    } else {
        let have = symio::read_sectors(&root);
        let lib = Library::open(&root);
        have.iter()
            .find(|s| s.0 == first.0)
            .cloned()
            .or_else(|| lib.sectors.first().map(|s| (s.code.clone(), s.name.clone())))
            .or_else(|| have.first().cloned())
            .ok_or_else(|| format!("Die Bibliothek {} hat keinen Sektor.", root.display()))?
    };
    Ok((root, new, sector))
}

/// Platz im Ziel: Sektor, Gruppe, Nummer.
type Slot = (String, String, String);

/// Vorschau und Schreiben teilen sich diese Rechnung: Zielkennung je Symbol bei der gewählten Handlung.
fn plan_rows(w: &mut Workspace, src: &Source, root: &Path, new: bool, target: &ImportTarget, sector: &(String, String), choices: &[ImportChoice]) -> Vec<(ImportRow, Option<Slot>)> {
    let mut taken: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut out = Vec::new();
    let tgroup = target.group.trim().to_string();
    for s in &src.symbols {
        // ohne eigenen Sektor (neue Bibliothek): der der Quelle, jedes Symbol in seinem
        let sec = if new { s.sector.0.clone() } else { sector.0.clone() };
        let grp = if tgroup.is_empty() {
            if valid_group(&s.group.0) {
                s.group.0.clone()
            } else {
                "I".into()
            }
        } else {
            tgroup.clone()
        };
        let path_of = |item: &str| root.join(&sec).join(&grp).join(format!("{item}.ews"));
        let conflict = !s.item.is_empty() && path_of(&s.item).is_file();
        let same = conflict && std::fs::read(path_of(&s.item)).ok().zip(symio::renumber(&s.bytes, &format!("{sec}{grp}{}", s.item)).ok()).is_some_and(|(a, b)| symio::same_symbol(&a, &b));
        let known = w.book.find(&s.id).is_some();
        let default = if same { ImportAction::Ueberspringen } else { ImportAction::Neu };
        let action = choices.iter().find(|c| c.id == s.id).map(|c| c.action).unwrap_or(default);
        let key = format!("{sec}/{grp}");
        let item = match action {
            ImportAction::Ueberspringen => None,
            ImportAction::Ersetzen if conflict => Some(s.item.clone()),
            _ if !s.item.is_empty() && !conflict && !taken.get(&key).is_some_and(|t| t.contains(&s.item)) => Some(s.item.clone()),
            _ => Some(symio::free_item(root, &sec, &grp, taken.get(&key).map(|v| v.as_slice()).unwrap_or(&[]))),
        };
        if let Some(i) = &item {
            taken.entry(key).or_default().push(i.clone());
        }
        let target_id = item.as_ref().map(|i| format!("{sec}{grp}{i}")).unwrap_or_default();
        let row = ImportRow { id: s.id.clone(), name: s.name.clone(), kind: s.kind.clone(), target_id, conflict, same, known, action };
        out.push((row, item.map(|i| (sec.clone(), grp.clone(), i))));
    }
    out
}

/// Vorschau: was wohin käme und wo es Konflikte gibt. Schreibt nichts.
pub fn import_preview(w: &mut Workspace, source: &ImportSource, target: &ImportTarget) -> Result<ImportPlan, String> {
    if !target.group.trim().is_empty() && !valid_group(target.group.trim()) {
        return Err(format!("Gruppe „{}“: ein bis drei Grossbuchstaben oder Ziffern.", target.group.trim()));
    }
    let src = read_source(w, source)?;
    if src.symbols.is_empty() {
        return Err(if src.unreadable.is_empty() { "Die Quelle enthält keine Symbole.".into() } else { format!("Keine lesbaren Symbole ({} Dateien unlesbar).", src.unreadable.len()) });
    }
    let (root, new, sector) = target_of(target, &src)?;
    let rows = plan_rows(w, &src, &root, new, target, &sector, &[]).into_iter().map(|r| r.0).collect();
    Ok(ImportPlan { rows, library_name: lib_name(&root), library: root.display().to_string(), new_library: new, sector, unreadable: src.unreadable })
}

/// Schreibt die Symbole nach der Vorschau; `choices` überstimmen die vorgeschlagene Handlung je Symbol.
pub fn import_apply(w: &mut Workspace, source: &ImportSource, target: &ImportTarget, choices: &[ImportChoice]) -> Result<ImportResult, String> {
    let src = read_source(w, source)?;
    let (root, new, sector) = target_of(target, &src)?;
    let rows = plan_rows(w, &src, &root, new, target, &sector, choices);
    let mut written = Vec::new();
    let mut skipped = 0;
    for ((row, place), s) in rows.into_iter().zip(src.symbols.iter()) {
        let Some((sec, grp, item)) = place else {
            skipped += 1;
            continue;
        };
        let sec_name = if new && sec == s.sector.0 && !s.sector.1.is_empty() { s.sector.1.clone() } else { sector.1.clone() };
        let grp_name = if target.group.trim().is_empty() {
            if s.group.1.is_empty() {
                grp.clone()
            } else {
                s.group.1.clone()
            }
        } else if target.group_name.trim().is_empty() {
            grp.clone()
        } else {
            target.group_name.trim().to_string()
        };
        let id = symio::add_symbol_file(&root, (&sec, &sec_name), (&grp, &grp_name), &item, &s.bytes).map_err(|e| format!("{} nicht schreibbar: {e}", row.id))?;
        written.push((row.id, id));
    }
    if !written.is_empty() {
        refresh_library(w, &root);
    }
    let name = lib_name(&root);
    let renamed = written.iter().filter(|(a, b)| a != b).count();
    let mut message = format!("{} Symbole nach {name} übernommen", written.len());
    if renamed > 0 {
        message.push_str(&format!(", {renamed} mit neuer Nummer"));
    }
    if skipped > 0 {
        message.push_str(&format!(", {skipped} übersprungen"));
    }
    message.push('.');
    Ok(ImportResult { library: root.display().to_string(), written, skipped, message })
}

// ------------------------------------------------------------------ Zeichnung

#[derive(Serialize, Clone, Debug)]
pub struct DrawingImport {
    pub shapes: Vec<DrawShape>,
    pub skipped: usize,
    /// Faktor, mit dem die Zeichnung verkleinert wurde (1: Originalgrösse)
    pub scale: f64,
    pub message: String,
}

/// Grösste Seite einer eingelesenen Zeichnung in pt: ein grosser Plan wird auf Symbolgrösse verkleinert.
pub const DRAWING_MAX: f64 = 80.0;

fn shape_of(p: &Prim) -> DrawShape {
    let mut d = DrawShape { width: 1.0, ..Default::default() };
    match p {
        Prim::Line(a, b) => {
            d.kind = "line".into();
            d.nums = vec![a[0], a[1], b[0], b[1]];
        }
        Prim::Poly(pts, closed) => {
            d.kind = "poly".into();
            d.pts = pts.clone();
            d.closed = *closed;
            let b = pts.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
            d.nums = vec![b[0], b[1], b[2] - b[0], b[3] - b[1]];
        }
        Prim::Oval(c, rx, ry) => {
            d.kind = "oval".into();
            d.nums = vec![c[0] - rx, c[1] - ry, 2.0 * rx, 2.0 * ry];
        }
        Prim::Arc(c, r, start, sweep) => {
            d.kind = "arc".into();
            d.nums = vec![c[0] - r, c[1] - r, 2.0 * r, 2.0 * r, *start, *sweep];
        }
        Prim::Text(at, t, size) => {
            d.kind = "text".into();
            d.text = t.clone();
            d.size = (*size * 10.0).round() / 10.0;
            d.nums = vec![at[0], at[1], t.chars().count() as f64 * size * 0.55, *size];
        }
    }
    d
}

/// Eine DXF- oder SVG-Zeichnung als Formen für die Zeichenfläche: um den Ursprung gelegt, ein grosser Plan auf
/// [`DRAWING_MAX`] verkleinert. Die Formen sind neu (`src` leer) und kommen zur Zeichnung dazu.
pub fn import_drawing(path: &Path) -> Result<DrawingImport, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{} nicht lesbar: {e}", path.display()))?;
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut d = match ext.as_str() {
        "dxf" => drawimport::read_dxf(&bytes)?,
        "svg" => drawimport::read_svg(&bytes)?,
        _ => return Err("Zeichnung als DXF oder SVG wählen.".into()),
    };
    if d.prims.is_empty() {
        return Err(if d.skipped > 0 {
            format!("Die Zeichnung enthält nur Schraffuren, Bemassungen oder Bilder ({} Objekte): im Zeichenprogramm auflösen.", d.skipped)
        } else {
            "Die Zeichnung ist leer.".into()
        });
    }
    let scale = d.fit(DRAWING_MAX);
    let shapes: Vec<DrawShape> = d.prims.iter().map(shape_of).collect();
    let mut message = format!("{} Formen eingelesen", shapes.len());
    if scale < 1.0 {
        message.push_str(&format!(", auf {:.0} % verkleinert", scale * 100.0));
    }
    if d.skipped > 0 {
        message.push_str(&format!(", {} Objekte nicht übernommen (Schraffuren, Bemassungen, Bilder)", d.skipped));
    }
    message.push('.');
    Ok(DrawingImport { shapes, skipped: d.skipped, scale, message })
}
