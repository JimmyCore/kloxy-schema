//! Symbol libraries (`Symbols.ewl/`, `Bibliotheken/*.ewl/`).
//!
//! ```text
//! Symbols.ewl/_index.txt        SECTORS n / name ET Elektrotechnik ...
//! Symbols.ewl/ET/_index.txt     GROUPS n  / name M Motoren ...
//! Symbols.ewl/ET/M/_index.txt   SYMBOLS n / item 017 ...
//! Symbols.ewl/ET/M/017.ews      symbol "ETM017"
//! ```

use crate::num::parse_nums;
use crate::raw::{Entry, Line, RawFile, Record};
use crate::text;
use std::path::{Path, PathBuf};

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
    let Ok(d) = crate::raw::read_limited(p) else { return vec![] };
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

/// A symbol file (`.ews`): drawing stream (GRAPHIC) + symbol texts (OBJECTS).
#[derive(Clone, Debug)]
pub struct SymbolFile {
    pub raw: RawFile,
    /// GRAPHIC lines without the closing `End`.
    pub graphic: Vec<Line>,
    pub objects: Vec<Record>,
}

impl SymbolFile {
    pub fn load(p: &Path) -> std::io::Result<SymbolFile> {
        let d = crate::raw::read_limited(p)?;
        Self::parse(&d).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    pub fn parse(d: &[u8]) -> Result<SymbolFile, crate::raw::ParseError> {
        let raw = RawFile::parse(d)?;
        let mut graphic: Vec<Line> = raw.section("GRAPHIC").map(|s| s.lines().cloned().collect()).unwrap_or_default();
        if graphic.last().map(|l| l.is("End")).unwrap_or(false) {
            graphic.pop();
        }
        let objects = raw.section("OBJECTS").map(|s| s.records().cloned().collect()).unwrap_or_default();
        Ok(SymbolFile { raw, graphic, objects })
    }

    fn g(&self, key: &str) -> Option<String> {
        self.graphic.iter().find(|l| l.key() == key.as_bytes()).map(|l| l.value_str())
    }

    /// Symbol id (`ETM017`)
    pub fn id(&self) -> String {
        self.g("symbol").unwrap_or_default()
    }

    pub fn name(&self) -> String {
        self.g("name").unwrap_or_default()
    }

    /// Symbol kind (`MGer_M`), empty for plain graphics.
    pub fn kind(&self) -> String {
        self.g("kind").or_else(|| self.objects.iter().find(|r| r.head_value() == "Symb").and_then(|r| r.get_str("kind"))).unwrap_or_default()
    }

    pub fn frame(&self) -> [f64; 4] {
        let v = self.graphic.iter().find(|l| l.key() == b"frame").map(|l| parse_nums(l.value())).unwrap_or_default();
        if v.len() >= 4 {
            [v[0], v[1], v[2], v[3]]
        } else {
            [-10.0, -10.0, 20.0, 20.0]
        }
    }

    /// The page `Ext` record for this symbol (number set by the caller).
    pub fn ext_record(&self) -> Record {
        let mut r = Record::new("Ext 0");
        r.lines.push(Line::new("cnt 0"));
        r.lines.extend(self.graphic.iter().cloned());
        r
    }

    /// Terminals of the symbol: (text, point relative to the insertion point).
    pub fn pins(&self) -> Vec<(String, [f64; 2])> {
        self.objects
            .iter()
            .filter(|r| r.head_value() == "sAns")
            .filter_map(|r| {
                let pt = r.get("pt").map(|l| parse_nums(l.value()))?;
                if pt.len() < 2 {
                    return None;
                }
                let txt = r.get("text").and_then(|l| l.payload.clone()).map(|p| text::decode(&p)).unwrap_or_default();
                Some((txt, [pt[0], pt[1]]))
            })
            .collect()
    }

    /// Whether this is a device (has a Symb object) or plain graphic.
    pub fn is_device(&self) -> bool {
        self.objects.iter().any(|r| matches!(r.head_value().as_str(), "Symb" | "Work"))
    }
}

/// One article of the manufacturer data files (`Artikeldaten/*.txt`,
/// UTF-8, tab separated, first row = column names).
#[derive(Clone, Debug)]
pub struct Article {
    /// article group, matches the symbol placeholder (`typ <K3L-10>`)
    pub group: String,
    pub typ: String,
    pub name: String,
    pub maker: String,
    /// all columns (name, value)
    pub fields: Vec<(String, String)>,
}

/// Reads all `*.txt` article files of a folder.
pub fn load_articles(dir: &Path) -> Vec<Article> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("txt")).unwrap_or(false)).collect();
    files.sort();
    for f in files {
        let Ok(d) = crate::raw::read_limited(&f) else { continue };
        let t = text::decode(&d);
        let mut lines = t.split(['\n', '\r']).filter(|l| !l.trim().is_empty());
        let Some(head) = lines.next() else { continue };
        let cols: Vec<String> = head.split('\t').map(|s| s.trim().to_string()).collect();
        let idx = |name: &str| cols.iter().position(|c| c == name);
        let (gi, ti, ni, mi) = (idx("Gruppe"), idx("Typ"), idx("Bezeichnung"), idx("Hersteller"));
        for l in lines {
            let v: Vec<&str> = l.split('\t').collect();
            let get = |i: Option<usize>| i.and_then(|i| v.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
            let typ = get(ti);
            if typ.is_empty() {
                continue;
            }
            out.push(Article { group: get(gi), typ, name: get(ni), maker: get(mi), fields: cols.iter().cloned().zip(v.iter().map(|s| s.trim().to_string())).filter(|(_, x)| !x.is_empty()).collect() });
        }
    }
    out
}

/// Article group placeholder of a library symbol (`typ <K3L-10>` -> `K3L-10`).
pub fn symbol_article_group(sym: &SymbolFile) -> Option<String> {
    let t = sym.objects.iter().find(|r| r.head_value() == "Symb")?.get_str("typ")?;
    let t = t.trim();
    t.strip_prefix('<').and_then(|x| x.strip_suffix('>')).map(|x| x.to_string())
}

/// Removes entries that are not records (helper for sections).
pub fn records_of(entries: &[Entry]) -> Vec<Record> {
    entries
        .iter()
        .filter_map(|e| match e {
            Entry::Record(r) => Some(r.clone()),
            _ => None,
        })
        .collect()
}
