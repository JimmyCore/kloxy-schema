//! Symbol files (`.ews`) of the libraries; the folder index of a library is `kxmodel::library`.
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
use std::path::Path;

pub use kxmodel::library::{Group, Library, Sector};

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

pub use kxmodel::articles::{load_articles, Article};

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
