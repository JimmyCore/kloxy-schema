//! The definitions that sit next to a library of symbol files: `<name>.kxl` beside `<name>.ewl` (see
//! `kxkxp::library`).
//!
//! A definition is the symbol as the program keeps it; the symbol file stays for programs that read only that. A
//! definition is used before the symbol file of the same id, unless the file was written after the definition was
//! made from it (its time stamp differs): then the file is newer and wins, so a library that is renewed or filled by
//! another program never serves an outdated definition.

use kxewf::library::SymbolFile;
use kxewf::session::SymbolLookupFn;
use kxewf::symdef::{definition_of, stamp_of, symbol_file_of};
use kxkxp::library::Library as Definitions;
use kxmodel::library::{Library, LibraryContent};
use kxmodel::symbol::SymbolDefinition;
use std::path::{Path, PathBuf};

/// The symbol `id` of `lib` as a symbol file: from the definition next to the library when it has one that is not
/// outdated, else the symbol file of the library.
pub fn lookup(lib: &Library, id: &str) -> Option<SymbolFile> {
    let file = lib.find(id).and_then(|p| SymbolFile::load(&p).ok());
    let Some(Ok(def)) = Definitions::twin_of(&lib.root).get(id) else { return file };
    if def.stamp != 0 && file.as_ref().is_some_and(|f| stamp_of(f) != def.stamp) {
        return file;
    }
    symbol_file_of(&def).ok().or(file)
}

/// Finds a symbol by its id in `libs`, the first that has it, for a session or a kloxy project; see [`lookup`].
pub fn symbol_lookup(libs: &[Library]) -> SymbolLookupFn {
    let libs = libs.to_vec();
    std::sync::Arc::new(move |id: &str| libs.iter().find_map(|l| lookup(l, id)))
}

/// The definition of the library symbol at `path` (`<library>/<sector>/<group>/<item>.ews`): the definition next to
/// the library when it is not outdated, else the one read from the symbol file.
pub fn read_library_symbol(path: &Path) -> Result<SymbolDefinition, String> {
    let file = SymbolFile::load(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let id = library_id(path);
    if let Some(root) = path.ancestors().nth(3) {
        if let Some(Ok(def)) = id.as_deref().and_then(|id| Definitions::twin_of(root).get(id)) {
            if def.stamp == 0 || stamp_of(&file) == def.stamp {
                return Ok(def);
            }
        }
    }
    definition_of(&file)
}

/// The id of a library symbol by its place in the library: sector, group and item (`FE/K/001.ews` is `FEK001`).
fn library_id(path: &Path) -> Option<String> {
    let item = path.file_stem()?.to_str()?;
    let group = path.parent()?;
    let sector = group.parent()?;
    Some(format!("{}{}{item}", sector.file_name()?.to_str()?, group.file_name()?.to_str()?))
}

/// Makes the definitions of the symbols `ids` of the library `root` from their symbol files. Without `create` only a
/// library that has definitions already is touched. A symbol file the model has no place for loses its definition and
/// is named in the error.
pub fn sync(root: &Path, ids: &[String], create: bool) -> Result<(), String> {
    let twin = Definitions::twin_of(root);
    if !create && !twin.dir.is_dir() {
        return Ok(());
    }
    let lib = Library::open(root);
    let mut refused = Vec::new();
    for id in ids {
        let made = lib.find(id).ok_or_else(|| "kein Symbol dieser Kennung".to_string()).and_then(|p| SymbolFile::load(&p).map_err(|e| e.to_string())).and_then(|f| definition_of(&f));
        match made {
            Ok(mut def) => {
                def.id = id.clone();
                twin.put(&def)?;
            }
            Err(e) => {
                twin.remove(id)?;
                refused.push(format!("{id}: {e}"));
            }
        }
    }
    if refused.is_empty() {
        Ok(())
    } else {
        Err(format!("Als Definition nicht ablegbar: {}", refused.join("; ")))
    }
}

/// Writes a library the program brings as the EWF library folder `<dir>/<name>.ewl` (see
/// `kxewf::symwrite::write_library`) and keeps the definitions beside it current where the library has them: every
/// symbol of `lib` is made again from its file, a symbol that was retired loses its definition. Returns the library
/// folder.
pub fn write_library(dir: &Path, lib: &LibraryContent) -> std::io::Result<PathBuf> {
    let root = kxewf::symwrite::write_library(dir, lib)?;
    let ids: Vec<String> = lib.symbols().map(|(group, item, _)| lib.id_of(group, item)).collect();
    sync(&root, &ids, false).map_err(std::io::Error::other)?;
    let twin = Definitions::twin_of(&root);
    if twin.dir.is_dir() {
        let files = Library::open(&root);
        let retired = |id: &str| {
            let rest = id.strip_prefix(lib.sector.0.as_str()).unwrap_or_default();
            lib.retired_groups.iter().any(|g| rest.starts_with(g.as_str())) || lib.retired_items.iter().any(|(g, i)| rest == format!("{g}{i}"))
        };
        for id in twin.ids().into_iter().filter(|id| retired(id) && files.find(id).is_none()) {
            twin.remove(&id).map_err(std::io::Error::other)?;
        }
    }
    Ok(root)
}

/// Takes the definition of the symbol `id` away (its symbol file is gone).
pub fn remove(root: &Path, id: &str) -> Result<(), String> {
    Definitions::twin_of(root).remove(id).map(|_| ())
}

/// Saves the definition `def` as a symbol of the library `root` (the sector folder must exist) in `group` (code, name;
/// a missing group is made) under `item`, or the next free number from 101 when `item` is `None`. The symbol file is
/// written; the definition beside the library follows with [`sync`]. Returns the id: sector, group and item.
pub fn save_symbol(root: &Path, sector: &str, group: (&str, &str), item: Option<&str>, def: &SymbolDefinition) -> Result<String, String> {
    kxewf::symwrite::save_definition(root, sector, group, item, def).map_err(|e| e.to_string())
}

/// Takes the symbol `id` out of the library `root`: its file, its line in the index and its definition.
pub fn remove_symbol(root: &Path, id: &str) -> Result<(), String> {
    let lib = Library::open(root);
    let place = lib.sectors.iter().find_map(|s| {
        let rest = id.strip_prefix(&s.code)?;
        s.groups.iter().find_map(|g| rest.strip_prefix(&g.code).filter(|i| g.items.iter().any(|x| x == i)).map(|i| (s.code.clone(), g.code.clone(), i.to_string())))
    });
    let (sector, group, item) = place.ok_or_else(|| format!("Symbol {id} gibt es nicht in {}.", root.display()))?;
    kxewf::symwrite::remove_symbol(root, &sector, &group, &item).map_err(|e| format!("Symbol {id} nicht löschbar: {e}"))?;
    remove(root, id)
}

/// The next free item number of a group from 101 on (the built-in symbols use the low numbers), also not in `taken`.
pub fn free_item(root: &Path, sector: &str, group: &str, taken: &[String]) -> String {
    kxewf::symio::free_item(root, sector, group, taken)
}

/// Puts the symbol file `bytes` into the library `root` (made when it is missing) as `sector` + `group` + `item`:
/// sector and group join the index when missing, the file takes the new id and replaces one of the same number. The
/// definitions beside the library follow with [`sync`]. Returns the id.
pub fn put_symbol_file(root: &Path, sector: (&str, &str), group: (&str, &str), item: &str, bytes: &[u8]) -> Result<String, String> {
    kxewf::symio::add_symbol_file(root, sector, group, item, bytes).map_err(|e| e.to_string())
}

/// What [`convert`] did to a library.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Converted {
    /// the folder of the definitions
    pub folder: String,
    /// the ids that now have a definition
    pub done: Vec<String>,
    /// the ids the model has no place for, with the reason; they stay symbol files only
    pub refused: Vec<(String, String)>,
}

/// Every symbol file of the library `root` as a definition in the folder next to it; the symbol files stay.
pub fn convert(root: &Path) -> Result<Converted, String> {
    let lib = Library::open(root);
    let twin = Definitions::twin_of(root);
    let mut out = Converted { folder: twin.dir.display().to_string(), ..Default::default() };
    for s in &lib.sectors {
        for g in &s.groups {
            for item in &g.items {
                let id = format!("{}{}{item}", s.code, g.code);
                let made = SymbolFile::load(&lib.path_of(&s.code, &g.code, item)).map_err(|e| e.to_string()).and_then(|f| definition_of(&f));
                match made {
                    Ok(mut def) => {
                        def.id = id.clone();
                        twin.put(&def)?;
                        out.done.push(id);
                    }
                    Err(e) => {
                        twin.remove(&id)?;
                        out.refused.push((id, e));
                    }
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ewf::read_symbol;
    use kxmodel::library::GroupContent;
    use kxmodel::symbol::{Form, Graphic};
    use kxmodel::{Family, Role};

    fn def(id: &str, name: &str) -> SymbolDefinition {
        let drawing = vec![Graphic { form: Form::Rect { area: [-10.0, -40.0, 40.0, 30.0] }, radius: None, look: Default::default() }];
        SymbolDefinition { id: id.into(), name: name.into(), role: Role::Main, family: Family::new("Ger_B"), device: true, frame: [-12.0, -42.0, 44.0, 44.0], drawing, ..Default::default() }
    }

    fn content(symbols: Vec<(&str, SymbolDefinition)>) -> LibraryContent {
        LibraryContent::new("Test", ("FE", "Firma Elektro"), vec![GroupContent::new("K", "Kontakte", symbols)])
    }

    /// A library `<dir>/Test.ewl` with the symbols FEK001 and FEK002.
    fn library(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("kxadapter-twin-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = write_library(&dir, &content(vec![("001", def("FEK001", "Eins")), ("002", def("FEK002", "Zwei"))])).unwrap();
        (dir, root)
    }

    #[test]
    fn a_library_converts_to_definitions_and_the_files_stay() {
        let (dir, root) = library("convert");
        let c = convert(&root).unwrap();
        assert_eq!(c.done, ["FEK001", "FEK002"]);
        assert!(c.refused.is_empty() && c.folder.ends_with("Test.kxl"), "{c:?}");
        assert_eq!(Definitions::twin_of(&root).ids(), ["FEK001", "FEK002"]);
        assert!(root.join("FE/K/001.ews").is_file(), "the symbol files stay");
        let lib = Library::open(&root);
        assert_eq!(lookup(&lib, "FEK002").unwrap().name(), "Zwei");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_definition_wins_over_the_symbol_file_of_the_same_id() {
        let (dir, root) = library("wins");
        let lib = Library::open(&root);
        assert_eq!(lookup(&lib, "FEK001").unwrap().name(), "Eins", "no definition: the symbol file");
        let mut def = definition_of(&lib.find("FEK001").and_then(|p| SymbolFile::load(&p).ok()).unwrap()).unwrap();
        def.name = "Aus der Definition".into();
        def.stamp = 0;
        Definitions::twin_of(&root).put(&def).unwrap();
        assert_eq!(lookup(&lib, "FEK001").unwrap().name(), "Aus der Definition");
        assert_eq!(lookup(&lib, "FEK002").unwrap().name(), "Zwei", "other symbols stay as they are");
        // a definition alone, without a symbol file, is found too
        def.id = "FEK009".into();
        Definitions::twin_of(&root).put(&def).unwrap();
        assert_eq!(lookup(&lib, "FEK009").unwrap().name(), "Aus der Definition");
        assert!(lookup(&lib, "FEK010").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_symbol_file_written_after_its_definition_wins() {
        let (dir, root) = library("outdated");
        convert(&root).unwrap();
        let file = root.join("FE/K/001.ews");
        // another program writes the file again: a new time stamp
        let mut bytes = std::fs::read(&file).unwrap();
        let text = String::from_utf8_lossy(&bytes).replace("name Eins", "name Neu").replace("secs ", "secs 9");
        bytes = text.into_bytes();
        std::fs::write(&file, bytes).unwrap();
        let lib = Library::open(&root);
        assert_eq!(lookup(&lib, "FEK001").unwrap().name(), "Neu");
        sync(&root, &["FEK001".to_string()], false).unwrap();
        assert_eq!(Definitions::twin_of(&root).get("FEK001").unwrap().unwrap().name, "Neu", "synced: the definition is current again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn syncing_creates_the_folder_only_when_asked_and_removing_takes_a_definition_away() {
        let (dir, root) = library("sync");
        sync(&root, &["FEK001".to_string()], false).unwrap();
        assert!(!Definitions::twin_of(&root).dir.exists(), "a library without definitions stays without");
        sync(&root, &["FEK001".to_string()], true).unwrap();
        assert_eq!(Definitions::twin_of(&root).ids(), ["FEK001"]);
        remove(&root, "FEK001").unwrap();
        assert!(Definitions::twin_of(&root).ids().is_empty());
        let e = sync(&root, &["FEK404".to_string()], true).unwrap_err();
        assert!(e.contains("FEK404"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writing_a_library_keeps_its_definitions_current() {
        let (dir, root) = library("write");
        assert_eq!(read_library_symbol(&root.join("FE/K/002.ews")).unwrap().name, "Zwei");
        convert(&root).unwrap();
        // a new version of the program renames one symbol and retires the other
        let mut next = content(vec![("001", def("FEK001", "Eins neu"))]);
        next.retired_items = vec![("K".into(), "002".into())];
        write_library(&dir, &next).unwrap();
        let twin = Definitions::twin_of(&root);
        assert_eq!(twin.ids(), ["FEK001"], "the retired symbol loses its definition");
        assert_eq!(twin.get("FEK001").unwrap().unwrap().name, "Eins neu");
        assert!(!root.join("FE/K/002.ews").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_saved_definition_reads_back_equal_and_removing_takes_file_index_and_definition() {
        let (dir, root) = library("save");
        convert(&root).unwrap();
        let mut mine = def("", "Eigenes");
        mine.article_group = "<K-PROBE>".into();
        let id = save_symbol(&root, "FE", ("E", "Eigene Symbole"), None, &mine).unwrap();
        assert_eq!(id, "FEE101");
        sync(&root, std::slice::from_ref(&id), true).unwrap();
        let back = read_library_symbol(&root.join("FE/E/101.ews")).unwrap();
        // the file holds what the writer makes of the definition (a bare look gets the format's defaults)
        let written = read_symbol(&crate::ewf::write_symbol(&SymbolDefinition { id: id.clone(), ..mine.clone() })).unwrap();
        assert_eq!(back, SymbolDefinition { stamp: back.stamp, ..written }, "the definition reads back as it was saved");
        assert_eq!((back.name.as_str(), back.article_group.as_str(), back.drawing[0].form.clone()), ("Eigenes", "<K-PROBE>", mine.drawing[0].form.clone()));
        assert!(back.stamp > 0, "a saved symbol has the time it was written");
        assert_eq!(kxmodel::library::groups_of(&root, "FE").last().map(|g| g.1.clone()), Some("Eigene Symbole".to_string()));
        assert_eq!(free_item(&root, "FE", "E", &[]), "102");
        assert_eq!(free_item(&root, "FE", "E", &["102".to_string()]), "103");
        // the same number again: the symbol is replaced
        assert_eq!(save_symbol(&root, "FE", ("E", "Eigene Symbole"), Some("101"), &def("", "Neu")).unwrap(), "FEE101");
        assert_eq!(read_symbol(&std::fs::read(root.join("FE/E/101.ews")).unwrap()).unwrap().name, "Neu");
        remove_symbol(&root, "FEE101").unwrap();
        assert!(!root.join("FE/E/101.ews").exists() && Library::open(&root).find("FEE101").is_none());
        assert!(Definitions::twin_of(&root).get("FEE101").is_none());
        assert!(remove_symbol(&root, "FEE101").unwrap_err().contains("gibt es nicht"));
        // a symbol file put into another library keeps its bytes under the new id
        let bytes = std::fs::read(root.join("FE/K/001.ews")).unwrap();
        let other = dir.join("Andere.ewl");
        assert_eq!(put_symbol_file(&other, ("XY", "Andere"), ("K", "Kontakte"), "005", &bytes).unwrap(), "XYK005");
        assert!(crate::ewf::same_symbol(&std::fs::read(other.join("XY/K/005.ews")).unwrap(), &crate::ewf::renumbered(&bytes, "XYK005").unwrap()));
        assert!(Library::open(&other).find("XYK005").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_symbol_the_model_has_no_place_for_is_named_and_stays_a_file() {
        let (dir, root) = library("refused");
        write_library(&dir, &content(vec![("003", def("FEK003", "Fremd"))])).unwrap();
        // another program writes a drawing command the model has no type for
        let bad = kxewf::symwrite::SymbolSpec { id: "FEK003".into(), name: "Fremd".into(), kind: "MGer_B".into(), stream: vec!["Wobble 1 2".into()], ..Default::default() };
        std::fs::write(root.join("FE/K/003.ews"), kxewf::symwrite::symbol_bytes(&bad)).unwrap();
        let c = convert(&root).unwrap();
        assert_eq!(c.done, ["FEK001", "FEK002"]);
        assert_eq!(c.refused.len(), 1);
        assert_eq!(c.refused[0].0, "FEK003");
        assert!(c.refused[0].1.contains("nicht abgebildet"), "{:?}", c.refused);
        assert_eq!(lookup(&Library::open(&root), "FEK003").unwrap().name(), "Fremd", "served from its file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
