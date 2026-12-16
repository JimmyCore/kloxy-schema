//! Library folders (`.ewl`): writing with a manifest, index files, saving single symbols.

use super::bytes::{now, symbol_bytes};
use super::spec::SymbolSpec;
use kxmodel::library::LibraryContent;
use kxmodel::symbol::SymbolDefinition;
use std::path::{Path, PathBuf};

/// File in a library folder that remembers what [`write_library`] wrote: one line `<id> <hash>` per symbol, the hash
/// over the file as written. A file whose hash no longer matches was changed by someone (symbol editor, by hand) and is
/// never replaced again.
pub const MANIFEST: &str = "_kloxy.txt";

/// FNV-1a over the bytes (stable across program versions, unlike the std hasher).
pub(crate) fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x0100_0000_01b3))
}

/// A symbol file without what changes on every write: the header (date) and the `secs` line.
pub(crate) fn timeless(b: &[u8]) -> Vec<u8> {
    let body = b.get(256..).unwrap_or(b);
    body.split(|c| *c == b'\n').filter(|l| !l.starts_with(b"secs ")).flat_map(|l| l.iter().copied().chain(std::iter::once(b'\n'))).collect()
}

fn read_manifest(root: &Path) -> Vec<(String, u64)> {
    read_text(&root.join(MANIFEST))
        .map(|t| {
            t.lines()
                .filter_map(|l| {
                    let (id, h) = l.trim().split_once(' ')?;
                    Some((id.to_string(), u64::from_str_radix(h.trim(), 16).ok()?))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn write_manifest(root: &Path, m: &[(String, u64)]) -> std::io::Result<()> {
    let mut m = m.to_vec();
    m.sort();
    std::fs::write(root.join(MANIFEST), m.iter().map(|(id, h)| format!("{id} {h:016x}\n")).collect::<String>())
}

/// Text of an index file: UTF-8, else MacRoman (like [`crate::library::Library::open`]); `None` if it is missing.
pub(crate) fn read_text(p: &Path) -> Option<String> {
    crate::raw::read_limited(p).ok().map(|b| crate::text::decode(&b))
}

/// The symbol file of a library symbol written now: its id is its place in the library, its time stamp and the date in
/// the header are now.
fn library_bytes(def: &SymbolDefinition, id: String) -> Vec<u8> {
    let (secs, date) = now();
    let def = SymbolDefinition { id, stamp: secs, ..def.clone() };
    crate::symdef::dated_bytes(&def, &date)
}

/// Writes the library folder `<dir>/<name>.ewl` with the sector of `lib` (other sectors of the folder stay).
/// The symbols of its groups are written when they are missing or when the program brings a new version of them, but
/// only as long as nobody changed the file since it was written (see [`MANIFEST`]): a symbol adapted in the symbol
/// editor stays as it is. The retired groups and symbols go under the same condition. Other files in the folder are
/// left alone. Returns the library folder.
pub fn write_library(dir: &Path, lib: &LibraryContent) -> std::io::Result<PathBuf> {
    let (name, sector, groups) = (&lib.name, (lib.sector.0.as_str(), lib.sector.1.as_str()), &lib.groups);
    let root = dir.join(format!("{name}.ewl"));
    let sec = root.join(sector.0);
    std::fs::create_dir_all(&sec)?;
    let index = |p: &Path, body: String| std::fs::write(p.join("_index.txt"), format!("{body}END\nEOF\n"));
    // sectors someone added are kept
    let mut sectors: Vec<(String, String)> = read_text(&root.join("_index.txt"))
        .map(|t| {
            t.lines()
                .filter_map(|l| l.trim().strip_prefix("name "))
                .map(|n| n.split_once(' ').map(|(c, n)| (c.to_string(), n.trim().to_string())).unwrap_or((n.to_string(), String::new())))
                .filter(|(c, _)| !c.is_empty())
                .collect()
        })
        .unwrap_or_default();
    match sectors.iter_mut().find(|s| s.0 == sector.0) {
        Some(s) => s.1 = sector.1.to_string(),
        None => sectors.insert(0, (sector.0.to_string(), sector.1.to_string())),
    }
    index(&root, format!("SECTORS {}\n{}", sectors.len(), sectors.iter().map(|s| format!("name {} {}\n", s.0, s.1)).collect::<String>()))?;
    // groups someone added (symbol editor) are read before the index is written again
    let mut all = read_groups(&root, sector.0);
    for gr in groups {
        if !all.iter().any(|g| g.0 == gr.code) {
            all.push((gr.code.clone(), gr.name.clone()));
        }
    }
    let mut manifest = read_manifest(&root);
    for gr in groups {
        let gd = sec.join(&gr.code);
        std::fs::create_dir_all(&gd)?;
        for (item, def) in &gr.symbols {
            let file = gd.join(format!("{item}.ews"));
            let id = lib.id_of(&gr.code, item);
            let known = manifest.iter().position(|(i, _)| *i == id);
            let new = library_bytes(def, id.clone());
            if let Ok(old) = std::fs::read(&file) {
                match known {
                    // changed since it was written: someone's symbol now
                    Some(k) if manifest[k].1 != fnv(&old) => continue,
                    // the same drawing, only the time differs: nothing to do
                    _ if timeless(&old) == timeless(&new) => {
                        if known.is_none() {
                            manifest.push((id, fnv(&old)));
                        }
                        continue;
                    }
                    // written by an older version without a manifest, or unchanged since: replaced below
                    _ => {}
                }
            }
            let tmp = gd.join(format!("{item}.ews.tmp"));
            std::fs::write(&tmp, &new)?;
            std::fs::rename(&tmp, &file)?;
            match known {
                Some(k) => manifest[k].1 = fnv(&new),
                None => manifest.push((id, fnv(&new))),
            }
        }
        // keep symbols someone added to the group (symbol editor)
        let mut items = read_items(&gd);
        for (item, _) in &gr.symbols {
            if !items.contains(item) {
                items.push(item.clone());
            }
        }
        items.sort();
        index(&gd, format!("SYMBOLS {}\n{}", items.len(), items.iter().map(|i| format!("item {i}\n")).collect::<String>()))?;
    }
    index(&sec, format!("GROUPS {}\n{}", all.len(), all.iter().map(|g| format!("name {} {}\n", g.0, g.1)).collect::<String>()))?;
    write_manifest(&root, &manifest)?;
    drop_groups(&root, sector.0, &lib.retired_groups.iter().map(String::as_str).collect::<Vec<_>>())?;
    for (group, item) in &lib.retired_items {
        drop_items(&root, sector.0, group, &[item.as_str()])?;
    }
    Ok(root)
}

/// Removes groups the program wrote and no longer brings. A group goes only when every symbol in it is still as the
/// program wrote it (see [`MANIFEST`]); a group with a changed or added symbol stays. Returns the removed codes.
fn drop_groups(root: &Path, sector: &str, codes: &[&str]) -> std::io::Result<Vec<String>> {
    let sec = root.join(sector);
    let mut manifest = read_manifest(root);
    let mut gone = Vec::new();
    for code in codes {
        let gd = sec.join(code);
        if !gd.is_dir() {
            continue;
        }
        let ours = read_items(&gd).iter().all(|item| {
            let id = format!("{sector}{code}{item}");
            let known = manifest.iter().find(|(i, _)| *i == id).map(|(_, h)| *h);
            std::fs::read(gd.join(format!("{item}.ews"))).ok().is_some_and(|b| known == Some(fnv(&b)))
        });
        if !ours {
            continue;
        }
        std::fs::remove_dir_all(&gd)?;
        manifest.retain(|(i, _)| !i.starts_with(&format!("{sector}{code}")));
        gone.push(code.to_string());
    }
    if !gone.is_empty() {
        let all: Vec<(String, String)> = read_groups(root, sector).into_iter().filter(|g| !gone.contains(&g.0)).collect();
        std::fs::write(
            sec.join("_index.txt"),
            format!(
                "GROUPS {}
{}END
EOF
",
                all.len(),
                all.iter()
                    .map(|g| format!(
                        "name {} {}
",
                        g.0, g.1
                    ))
                    .collect::<String>()
            ),
        )?;
        write_manifest(root, &manifest)?;
    }
    Ok(gone)
}

/// Removes single symbols of a group the program wrote and no longer brings, each only when it is still as the
/// program wrote it. Returns the removed items.
fn drop_items(root: &Path, sector: &str, code: &str, items: &[&str]) -> std::io::Result<Vec<String>> {
    let gd = root.join(sector).join(code);
    let mut manifest = read_manifest(root);
    let mut gone = Vec::new();
    for item in items {
        let file = gd.join(format!("{item}.ews"));
        let id = format!("{sector}{code}{item}");
        let known = manifest.iter().find(|(i, _)| *i == id).map(|(_, h)| *h);
        if std::fs::read(&file).ok().is_none_or(|b| known != Some(fnv(&b))) {
            continue;
        }
        std::fs::remove_file(&file)?;
        manifest.retain(|(i, _)| *i != id);
        gone.push(item.to_string());
    }
    if !gone.is_empty() {
        let left: Vec<String> = read_items(&gd).into_iter().filter(|i| !gone.contains(i)).collect();
        std::fs::write(gd.join("_index.txt"), format!("SYMBOLS {}\n{}END\nEOF\n", left.len(), left.iter().map(|i| format!("item {i}\n")).collect::<String>()))?;
        write_manifest(root, &manifest)?;
    }
    Ok(gone)
}

/// Item numbers listed in a group's `_index.txt`.
pub fn read_items(gd: &Path) -> Vec<String> {
    read_text(&gd.join("_index.txt")).map(|t| t.lines().filter_map(|l| l.trim().strip_prefix("item ").map(|s| s.trim().to_string())).collect()).unwrap_or_default()
}

/// Groups (code, name) of a library's sector.
pub fn read_groups(root: &Path, sector: &str) -> Vec<(String, String)> {
    read_text(&root.join(sector).join("_index.txt"))
        .map(|t| {
            t.lines()
                .filter_map(|l| l.trim().strip_prefix("name "))
                .map(|n| {
                    let mut it = n.splitn(2, ' ');
                    (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").trim().to_string())
                })
                .filter(|(c, _)| !c.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Saves one symbol into a library (the sector folder must exist). `item: None` takes the next free
/// number from 101 on (the built-in symbols use the low numbers); a missing group is created.
/// The symbol id becomes sector + group + item. Returns the id.
pub fn save_symbol(root: &Path, sector: &str, group: (&str, &str), item: Option<&str>, spec: &SymbolSpec) -> std::io::Result<String> {
    save_with(root, sector, group, item, |id| symbol_bytes(&SymbolSpec { id: id.to_string(), ..spec.clone() }))
}

/// Saves the definition `def` into a library like [`save_symbol`]: its id is its place in the library, its time stamp
/// is now. Returns the id.
pub fn save_definition(root: &Path, sector: &str, group: (&str, &str), item: Option<&str>, def: &SymbolDefinition) -> std::io::Result<String> {
    save_with(root, sector, group, item, |id| library_bytes(def, id.to_string()))
}

fn save_with(root: &Path, sector: &str, group: (&str, &str), item: Option<&str>, bytes: impl FnOnce(&str) -> Vec<u8>) -> std::io::Result<String> {
    let sec = root.join(sector);
    let mut groups = read_groups(root, sector);
    if !groups.iter().any(|g| g.0 == group.0) {
        groups.push((group.0.to_string(), group.1.to_string()));
        let body = format!("GROUPS {}\n{}", groups.len(), groups.iter().map(|g| format!("name {} {}\n", g.0, g.1)).collect::<String>());
        std::fs::write(sec.join("_index.txt"), format!("{body}END\nEOF\n"))?;
    }
    let gd = sec.join(group.0);
    std::fs::create_dir_all(&gd)?;
    let mut items = read_items(&gd);
    let item = match item {
        Some(i) => i.to_string(),
        None => (101..).map(|n| format!("{n:03}")).find(|i| !items.contains(i) && !gd.join(format!("{i}.ews")).exists()).unwrap(),
    };
    let id = format!("{sector}{}{item}", group.0);
    let tmp = gd.join(format!("{item}.ews.tmp"));
    std::fs::write(&tmp, bytes(&id))?;
    std::fs::rename(&tmp, gd.join(format!("{item}.ews")))?;
    if !items.contains(&item) {
        items.push(item.clone());
        items.sort();
    }
    write_items(&gd, &items)?;
    Ok(id)
}

fn write_items(gd: &Path, items: &[String]) -> std::io::Result<()> {
    std::fs::write(gd.join("_index.txt"), format!("SYMBOLS {}\n{}END\nEOF\n", items.len(), items.iter().map(|i| format!("item {i}\n")).collect::<String>()))
}

/// Takes the symbol `item` of a group out of the library: its file and its line in the group's index.
pub fn remove_symbol(root: &Path, sector: &str, group: &str, item: &str) -> std::io::Result<()> {
    let gd = root.join(sector).join(group);
    std::fs::remove_file(gd.join(format!("{item}.ews")))?;
    let items: Vec<String> = read_items(&gd).into_iter().filter(|i| i != item).collect();
    write_items(&gd, &items)
}

#[cfg(test)]
mod edit_tests {
    use super::*;
    use crate::library::{Library, SymbolFile};
    use crate::symwrite::{spec_from_file, FieldSpec};
    use kxmodel::library::GroupContent;

    #[test]
    fn ewf_symbol_gets_a_field_and_is_saved_as_company_symbol() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Bibliotheken/Elektrotechnik.ewl/ET/B/005.ews");
        if !src.exists() {
            return;
        }
        let orig = SymbolFile::load(&src).unwrap();
        let mut spec = spec_from_file(&orig);
        assert_eq!(spec.kind, "MGer_B");
        assert_eq!(spec.pins.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["1", "2", "4"]);
        assert_eq!(spec.fields.iter().find(|f| f.kind == "sOrt").unwrap().size, 15.0, "sticky size resolved");
        spec.fields.push(FieldSpec { kind: "sBez".into(), rect: [-85.0, -62.0, 50.0, 15.0], size: 15.0, just: 2, ..Default::default() });
        spec.name = "Temperaturschalter mit Bezeichnung".into();
        // a library to save into
        let dir = std::env::temp_dir().join(format!("kxewf-symed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = write_library(&dir, &firma(vec![GroupContent::new("B", "Fühler", vec![])])).unwrap();
        let id = save_symbol(&root, "FH", ("E", "Eigene Symbole"), None, &spec).unwrap();
        assert_eq!(id, "FHE101");
        let id2 = save_symbol(&root, "FH", ("E", "Eigene Symbole"), None, &spec).unwrap();
        assert_eq!(id2, "FHE102", "next free number");
        let lib = Library::open(&root);
        let s = SymbolFile::load(&lib.find("FHE101").unwrap()).unwrap();
        assert_eq!(s.name(), "Temperaturschalter mit Bezeichnung");
        assert!(s.objects.iter().any(|r| r.head_value() == "sBez"));
        assert_eq!(s.pins(), orig.pins());
        assert_eq!(crate::draw::symbol_prims(&s, [0.0, 0.0]).len(), crate::draw::symbol_prims(&orig, [0.0, 0.0]).len(), "same drawing (empty sBez draws nothing)");
        // the library renewed by the built-in writer keeps the group and symbols saved here
        write_library(&dir, &firma(vec![GroupContent::new("B", "Fühler", vec![])])).unwrap();
        assert!(Library::open(&root).find("FHE102").is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The library «Firma» with the sector FH and `groups`.
    fn firma(groups: Vec<GroupContent>) -> LibraryContent {
        LibraryContent::new("Firma", ("FH", "Firma HLK"), groups)
    }

    fn built_in(name: &str) -> LibraryContent {
        let spec = SymbolSpec { id: "FHB001".into(), name: name.into(), kind: "MGer_B".into(), frame: [-12.0, -12.0, 24.0, 24.0], stream: vec!["Line 0 0 0-10".into()], ..Default::default() };
        let def = crate::symdef::definition_of(&SymbolFile::parse(&symbol_bytes(&spec)).unwrap()).unwrap();
        firma(vec![GroupContent::new("B", "Fühler", vec![("001", def)])])
    }

    fn temp(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kxewf-symlib-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Starting the program rewrites the built-in symbols, but never one that somebody changed.
    #[test]
    fn built_in_symbols_are_renewed_but_edited_ones_stay() {
        let dir = temp("renew");
        let root = write_library(&dir, &built_in("Fühler")).unwrap();
        let file = root.join("FH/B/001.ews");
        let first = std::fs::read(&file).unwrap();
        // same version: the file stays byte for byte as it is (no new timestamp)
        write_library(&dir, &built_in("Fühler")).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), first);
        // new version in the program, file unchanged: it is replaced
        write_library(&dir, &built_in("Fühler neu")).unwrap();
        assert_eq!(SymbolFile::load(&file).unwrap().name(), "Fühler neu");
        // changed in the symbol editor: stays through every further version
        let mut mine = spec_from_file(&SymbolFile::load(&file).unwrap());
        mine.name = "Fühler der Firma".into();
        save_symbol(&root, "FH", ("B", "Fühler"), Some("001"), &mine).unwrap();
        write_library(&dir, &built_in("Fühler noch neuer")).unwrap();
        assert_eq!(SymbolFile::load(&file).unwrap().name(), "Fühler der Firma");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Retired groups and symbols go when nobody changed them; a changed one stays.
    #[test]
    fn retired_groups_and_symbols_go_unless_changed() {
        let dir = temp("retired");
        let sym = built_in("Fühler").groups.remove(0).symbols.remove(0).1;
        let old = |code: &str| GroupContent::new(code, code, vec![("001", sym.clone())]);
        let mut lib = firma(vec![old("B"), old("K"), old("U"), GroupContent::new("V", "V", vec![("001", sym.clone()), ("002", sym.clone())])]);
        let root = write_library(&dir, &lib).unwrap();
        std::fs::write(root.join("FH/U/001.ews"), b"changed").unwrap();
        lib.groups.truncate(1);
        lib.groups.push(GroupContent::new("V", "V", vec![("001", sym.clone())]));
        lib.retired_groups = vec!["K".into(), "U".into()];
        lib.retired_items = vec![("V".into(), "002".into())];
        write_library(&dir, &lib).unwrap();
        let groups: Vec<String> = read_groups(&root, "FH").into_iter().map(|g| g.0).collect();
        assert!(!groups.contains(&"K".to_string()) && !root.join("FH/K").exists(), "{groups:?}");
        assert!(groups.contains(&"U".to_string()), "the changed group stays: {groups:?}");
        assert_eq!(read_items(&root.join("FH/V")), ["001"], "the retired symbol goes");
        assert!(!root.join("FH/V/002.ews").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A library of an older version (without the list of written symbols) is renewed as before.
    #[test]
    fn library_without_manifest_is_renewed() {
        let dir = temp("old");
        let root = write_library(&dir, &built_in("alt")).unwrap();
        std::fs::remove_file(root.join(MANIFEST)).unwrap();
        write_library(&dir, &built_in("neu")).unwrap();
        assert_eq!(SymbolFile::load(&root.join("FH/B/001.ews")).unwrap().name(), "neu");
        assert!(read_manifest(&root).iter().any(|(id, _)| id == "FHB001"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A second sector of the library stays; index files in MacRoman are read correctly.
    #[test]
    fn other_sectors_and_macroman_indexes_stay() {
        let dir = temp("sectors");
        let root = write_library(&dir, &built_in("Fühler")).unwrap();
        std::fs::write(root.join("_index.txt"), "SECTORS 2\nname FH Firma HLK\nname XY Eigenes\nEND\nEOF\n").unwrap();
        std::fs::create_dir_all(root.join("XY")).unwrap();
        // "Fühler" in MacRoman (ü = 0x9F)
        std::fs::write(root.join("FH/_index.txt"), b"GROUPS 2\nname B F\x9fhler\nname Q Schalter\nEND\nEOF\n").unwrap();
        write_library(&dir, &built_in("Fühler")).unwrap();
        let sectors = std::fs::read_to_string(root.join("_index.txt")).unwrap();
        assert!(sectors.starts_with("SECTORS 2\n") && sectors.contains("name XY Eigenes"), "{sectors}");
        assert_eq!(read_groups(&root, "FH"), vec![("B".to_string(), "Fühler".to_string()), ("Q".to_string(), "Schalter".to_string())]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
