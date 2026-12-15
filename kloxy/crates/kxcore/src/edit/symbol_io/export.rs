//! Export: choose symbols of a library and write them as a `.kloxysym` package or an `.ewl` folder.

use super::package::{PackageManifest, PackedSymbol, MANIFEST, PACKAGE_EXT};
use kxewf::library::SymbolFile;
use kxmodel::library::Library;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What is exported: a library, optionally narrowed to a sector, a group or one symbol.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ExportScope {
    /// Folder of the library (`…/Firma Elektro.ewl`)
    pub library: String,
    pub sector: Option<String>,
    pub group: Option<String>,
    /// Id of a symbol (`FEK001`)
    pub symbol: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ExportResult {
    pub path: String,
    pub symbols: usize,
    pub message: String,
}

/// A symbol of a library with its place.
pub(super) struct Placed {
    pub(super) sector: (String, String),
    pub(super) group: (String, String),
    pub(super) item: String,
    pub(super) path: PathBuf,
}

pub(super) fn lib_name(root: &Path) -> String {
    root.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Symbole".into())
}

pub(super) fn select(lib: &Library, scope: &ExportScope) -> Vec<Placed> {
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

/// Files (path in the package, content).
type Files = Vec<(String, Vec<u8>)>;

/// The files of an `.ewl` folder with the chosen symbols (relative paths, `/`), plus the table of contents.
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
            crc: format!("{:08x}", kxcatalog::zip::crc32(&bytes)),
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

/// Exports symbols: to `to` as a package (extension `.kloxysym`), otherwise as an `.ewl` folder (`to` itself if it ends
/// in `.ewl`, else `to/<library>.ewl`). An existing library folder is never overwritten.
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
        kxmodel::files::write_atomic(to, &kxcatalog::zip::write(&all)).map_err(|e| format!("{} nicht schreibbar: {e}", to.display()))?;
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
