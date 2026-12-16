//! The folder index of a symbol library (`Symbols.ewl/`, `Bibliotheken/*.ewl/`): sectors, groups and items by name.
//! It reads only the index files and the folder layout, so it knows no symbol format beyond the `.ews` extension.
//!
//! ```text
//! Symbols.ewl/_index.txt        SECTORS n / name ET Elektrotechnik ...
//! Symbols.ewl/ET/_index.txt     GROUPS n  / name M Motoren ...
//! Symbols.ewl/ET/M/_index.txt   SYMBOLS n / item 017 ...
//! Symbols.ewl/ET/M/017.ews      symbol "ETM017"
//! ```

use crate::symbol::SymbolDefinition;
use crate::text;
use std::path::{Path, PathBuf};

/// Reads the symbol at a path of a library into its definition; the layer that knows the symbol file format gives it.
pub type ReadSymbol = fn(&Path) -> Result<SymbolDefinition, String>;

/// Writes a library a program brings into the folder `dir` as `<name>` and returns the library folder; the layer that
/// knows the symbol file format gives it.
pub type WriteLibrary = fn(&Path, &LibraryContent) -> std::io::Result<PathBuf>;

/// A group of symbols a program brings, each by its item number in the group (`001`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupContent {
    pub code: String,
    pub name: String,
    pub symbols: Vec<(String, SymbolDefinition)>,
}

/// The symbols a program brings for one sector of a library. Writing it adds what is missing and renews what the
/// program changed, but never a symbol someone changed since it was written; groups and symbols others added stay.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibraryContent {
    /// the name of the library folder
    pub name: String,
    /// code and name of the sector
    pub sector: (String, String),
    pub groups: Vec<GroupContent>,
    /// groups an earlier version brought and this one no longer does: they go unless someone changed a symbol in them
    pub retired_groups: Vec<String>,
    /// single symbols (group, item) an earlier version brought: they go unless someone changed them
    pub retired_items: Vec<(String, String)>,
}

impl LibraryContent {
    pub fn new(name: &str, sector: (&str, &str), groups: Vec<GroupContent>) -> LibraryContent {
        LibraryContent { name: name.into(), sector: (sector.0.into(), sector.1.into()), groups, ..Default::default() }
    }

    /// Every symbol with its group code and item number.
    pub fn symbols(&self) -> impl Iterator<Item = (&str, &str, &SymbolDefinition)> {
        self.groups.iter().flat_map(|g| g.symbols.iter().map(move |(item, def)| (g.code.as_str(), item.as_str(), def)))
    }

    /// The id of a symbol of the library: sector, group and item (`FEK001`).
    pub fn id_of(&self, group: &str, item: &str) -> String {
        format!("{}{group}{item}", self.sector.0)
    }
}

impl GroupContent {
    pub fn new(code: &str, name: &str, symbols: Vec<(&str, SymbolDefinition)>) -> GroupContent {
        GroupContent { code: code.into(), name: name.into(), symbols: symbols.into_iter().map(|(i, d)| (i.to_string(), d)).collect() }
    }
}

#[derive(Clone, Debug)]
pub struct Group {
    pub code: String,
    pub name: String,
    pub items: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Sector {
    pub code: String,
    pub name: String,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug)]
pub struct Library {
    pub root: PathBuf,
    pub name: String,
    pub sectors: Vec<Sector>,
}

/// A name an index may give to a folder or a file of the library: one path part, never `..` or a drive.
fn is_part(name: &str) -> bool {
    !name.is_empty() && name != ".." && name != "." && !name.contains(['/', '\\', ':'])
}

fn read_index(p: &Path) -> Vec<(String, String)> {
    let Ok(d) = text::read_limited(p) else { return vec![] };
    let t = text::decode(&d);
    t.lines()
        .filter_map(|l| {
            let l = l.trim_end_matches('\r');
            if let Some(r) = l.strip_prefix("name ") {
                let (c, n) = r.split_once(' ').unwrap_or((r, ""));
                Some((c.to_string(), n.to_string()))
            } else {
                l.strip_prefix("item ").map(|r| (r.trim().to_string(), String::new()))
            }
        })
        .filter(|(code, _)| is_part(code))
        .collect()
}

/// The sectors (code, name) the index of the library `root` lists, also those without symbols.
pub fn sectors_of(root: &Path) -> Vec<(String, String)> {
    read_index(&root.join("_index.txt")).into_iter().map(|(c, n)| (c, n.trim().to_string())).collect()
}

/// The groups (code, name) the index of a sector lists, also those without symbols.
pub fn groups_of(root: &Path, sector: &str) -> Vec<(String, String)> {
    if !is_part(sector) {
        return vec![];
    }
    read_index(&root.join(sector).join("_index.txt")).into_iter().map(|(c, n)| (c, n.trim().to_string())).collect()
}

impl Library {
    pub fn open(root: &Path) -> Library {
        let mut sectors = Vec::new();
        let mut sec_list = read_index(&root.join("_index.txt"));
        if sec_list.is_empty() {
            // no index: use folders
            if let Ok(rd) = std::fs::read_dir(root) {
                for e in rd.flatten() {
                    if e.path().is_dir() {
                        sec_list.push((e.file_name().to_string_lossy().into(), String::new()));
                    }
                }
            }
        }
        for (code, name) in sec_list {
            let sdir = root.join(&code);
            if !sdir.is_dir() {
                continue;
            }
            let mut groups = Vec::new();
            for (gcode, gname) in read_index(&sdir.join("_index.txt")) {
                let gdir = sdir.join(&gcode);
                if !gdir.is_dir() {
                    continue;
                }
                let mut items: Vec<String> = read_index(&gdir.join("_index.txt")).into_iter().map(|(c, _)| c).collect();
                if items.is_empty() {
                    if let Ok(rd) = std::fs::read_dir(&gdir) {
                        let mut v: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".ews")).map(String::from)).collect();
                        v.sort();
                        items = v;
                    }
                }
                items.retain(|i| gdir.join(format!("{i}.ews")).exists());
                if !items.is_empty() {
                    groups.push(Group { code: gcode, name: gname, items });
                }
            }
            sectors.push(Sector { code, name, groups });
        }
        let name = root.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        Library { root: root.to_path_buf(), name, sectors }
    }

    pub fn path_of(&self, sector: &str, group: &str, item: &str) -> PathBuf {
        self.root.join(sector).join(group).join(format!("{item}.ews"))
    }

    /// Path of a symbol id like `ETM017`.
    pub fn find(&self, id: &str) -> Option<PathBuf> {
        for s in &self.sectors {
            if let Some(rest) = id.strip_prefix(&s.code) {
                for g in &s.groups {
                    if let Some(item) = rest.strip_prefix(&g.code) {
                        let p = self.path_of(&s.code, &g.code, item);
                        if p.exists() {
                            return Some(p);
                        }
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_content_lists_its_symbols_by_group_and_names_their_ids() {
        let def = SymbolDefinition::default();
        let lib = LibraryContent::new(
            "Firma",
            ("FE", "Firma Elektro"),
            vec![GroupContent::new("K", "Schütze", vec![("001", def.clone()), ("002", def.clone())]), GroupContent::new("X", "Klemmen", vec![("001", def)])],
        );
        let ids: Vec<String> = lib.symbols().map(|(g, i, _)| lib.id_of(g, i)).collect();
        assert_eq!(ids, ["FEK001", "FEK002", "FEX001"]);
        assert!(lib.retired_groups.is_empty() && lib.retired_items.is_empty());
    }

    #[test]
    fn the_index_lists_sectors_and_groups_also_without_symbols() {
        let root = std::env::temp_dir().join(format!("kxmodel-library-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("FE")).unwrap();
        std::fs::write(root.join("_index.txt"), "SECTORS 1\nname FE Firma Elektro\nEND\nEOF\n").unwrap();
        std::fs::write(root.join("FE/_index.txt"), "GROUPS 2\nname K Schütze \nname X Klemmen\nEND\nEOF\n").unwrap();
        assert_eq!(sectors_of(&root), [("FE".to_string(), "Firma Elektro".to_string())]);
        assert_eq!(groups_of(&root, "FE"), [("K".to_string(), "Schütze".to_string()), ("X".to_string(), "Klemmen".to_string())]);
        assert!(groups_of(&root, "..").is_empty() && groups_of(&root, "XY").is_empty());
        assert!(Library::open(&root).sectors[0].groups.is_empty(), "the folder index lists only groups with symbols");
        let _ = std::fs::remove_dir_all(&root);
    }
}
