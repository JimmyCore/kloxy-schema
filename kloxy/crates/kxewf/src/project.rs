//! EWF Pro projects: `Name.ewf/` folder with `main.ewm` and one
//! `NNNN.ewd` per page (file name = page number, 4 digits).
//!
//! main.ewm sections:
//! * `PAGES`        `Pge i`: num, idx, fmt, cre, mod, anl, ort, txt
//! * `TYPES`        article types with usage count
//! * `KENNZEICHEN`  `Ken i`: device tags (BMK): used, kind, fun, num, anl, ort, txt
//! * `SYMBOLS`      `Sym i`: every placed symbol of every page:
//!   sign, kind, lage, pt (y measured from the top!), pge (Pge index),
//!   sym (partner/master symbol), ken (Ken index), typ, txt, name, ans..., kle
//! * `KLEMMEN`, `CONNECT`, `CABINET`, `EXTENSION`
//!
//! On a page, every object of a placed symbol carries `sym i` = its `Sym i`.

use crate::doc::{write_atomic, Doc};
use crate::num::{fmt_nums, parse_nums};
use crate::raw::{Entry, Line, ParseError, RawFile, Record};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct PageInfo {
    /// Pge index (1 based) as used in `pge` of Sym records.
    pub index: i64,
    pub num: i64,
    pub txt: String,
    pub fmt: String,
}

#[derive(Clone)]
pub struct Project {
    pub dir: PathBuf,
    /// Die Projektdatei, geteilt (`Arc`): Rückgängig-Schnappschuss und Lese-Kopie kopieren nur den Zeiger, erst das
    /// Ändern (`main_mut`) kopiert sie (Copy-on-Write). Bei grossen Projekten sonst ~3 ms je Kopie.
    pub main: std::sync::Arc<RawFile>,
    pub pages: Vec<PageInfo>,
    main_modified: bool,
}

pub fn page_file_name(num: i64) -> String {
    format!("{:04}.ewd", num)
}

impl Project {
    pub fn open(dir: &Path) -> std::io::Result<Project> {
        let data = std::fs::read(dir.join("main.ewm"))?;
        let main = RawFile::parse(&data).map_err(|e: ParseError| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut p = Project { dir: dir.to_path_buf(), main: std::sync::Arc::new(main), pages: Vec::new(), main_modified: false };
        p.reload_pages();
        Ok(p)
    }

    /// Die Projektdatei zum Ändern (kopiert sie, wenn sie geteilt ist).
    pub fn main_mut(&mut self) -> &mut RawFile {
        std::sync::Arc::make_mut(&mut self.main)
    }

    pub fn reload_pages(&mut self) {
        self.pages = page_infos(&self.main);
    }
}

/// Die Blätter, wie die Projektdatei sie nennt, nach Blattnummer.
pub(crate) fn page_infos(main: &RawFile) -> Vec<PageInfo> {
    let mut pages: Vec<PageInfo> = main
        .section("PAGES")
        .map(|s| {
            s.records()
                .map(|r| PageInfo {
                    index: r.head_value().trim().parse().unwrap_or(0),
                    num: r.get_str("num").and_then(|v| v.trim().parse().ok()).unwrap_or(0),
                    txt: r.get_str("txt").unwrap_or_default(),
                    fmt: r.get_str("fmt").unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();
    // EWF führt die Blätter in der Reihenfolge, in der sie angelegt wurden; gezeigt, gedruckt und
    // verzeichnet werden sie nach Blattnummer (main.ewm bleibt unverändert).
    pages.sort_by_key(|p| p.num);
    pages
}

impl Project {
    pub fn page_path(&self, num: i64) -> PathBuf {
        self.dir.join(page_file_name(num))
    }

    pub fn load_page(&self, num: i64) -> std::io::Result<Doc> {
        Doc::load(&self.page_path(num))
    }

    pub fn page_by_index(&self, index: i64) -> Option<&PageInfo> {
        self.pages.iter().find(|p| p.index == index)
    }

    pub fn page_by_num(&self, num: i64) -> Option<&PageInfo> {
        self.pages.iter().find(|p| p.num == num)
    }

    pub fn header(&self, key: &str) -> Option<String> {
        self.main.section("HEADER").and_then(|s| s.get_str(key))
    }

    pub fn symbols(&self) -> impl Iterator<Item = &Record> {
        self.main.section("SYMBOLS").into_iter().flat_map(|s| s.records())
    }

    pub fn sym(&self, i: i64) -> Option<&Record> {
        self.main.section("SYMBOLS").and_then(|s| find_record(s, i))
    }

    pub fn kens(&self) -> impl Iterator<Item = &Record> {
        self.main.section("KENNZEICHEN").into_iter().flat_map(|s| s.records())
    }

    pub fn ken(&self, i: i64) -> Option<&Record> {
        self.main.section("KENNZEICHEN").and_then(|s| find_record(s, i))
    }

    pub fn next_sym_index(&self) -> i64 {
        self.symbols().map(rec_index).max().unwrap_or(0) + 1
    }

    /// Resets the "changed" flag of main.ewm (used when restoring an unchanged state).
    pub fn clear_modified(&mut self) {
        self.main_modified = false;
    }

    pub fn mark_modified(&mut self) {
        self.main_modified = true;
    }

    pub fn is_modified(&self) -> bool {
        self.main_modified
    }

    /// Paper height of a page (needed for the y flip in main.ewm).
    pub fn paper_height(doc: &Doc) -> f64 {
        let p = doc.header().paper;
        p[1] + p[3]
    }

    /// `lage` text: "<page num>.<column>"
    pub fn lage(doc: &Doc, page_num: i64, x: f64) -> String {
        format!("{}.{}", page_num, doc.header().path_at(x))
    }

    /// Adds or replaces a Sym record (keeps section order by index).
    pub fn put_sym(&mut self, rec: Record) {
        let idx = rec_index(&rec);
        let sec = std::sync::Arc::make_mut(&mut self.main).section_or_insert("SYMBOLS", Some("KLEMMEN"));
        let mut done = false;
        for e in sec.entries.iter_mut() {
            if let Entry::Record(r) = e {
                if rec_index(r) == idx {
                    *r = rec.clone();
                    done = true;
                    break;
                }
            }
        }
        if !done {
            sec.entries.push(Entry::Record(rec));
        }
        let n = sec.records().count();
        sec.set_count(n);
        self.main_modified = true;
    }

    /// Removes Sym records and references to them (partners, cabinet).
    pub fn remove_syms(&mut self, ids: &[i64]) {
        if ids.is_empty() {
            return;
        }
        // usage counts of the removed symbols
        let removed: Vec<(Option<i64>, Option<String>)> =
            self.symbols().filter(|r| ids.contains(&rec_index(r))).map(|r| (r.get_str("ken").and_then(|v| v.trim().parse().ok()), r.get_str("typ"))).collect();
        for (ken, typ) in removed {
            if let Some(k) = ken {
                self.ken_used_delta(k, -1);
            }
            if let Some(t) = typ {
                self.type_cnt_delta(&t, -1);
            }
        }
        if let Some(sec) = std::sync::Arc::make_mut(&mut self.main).section_mut("SYMBOLS") {
            sec.entries.retain(|e| !matches!(e, Entry::Record(r) if ids.contains(&rec_index(r))));
            for r in sec.records_mut() {
                // every reference line (incl. `sym` in `que` blocks), one by one
                r.remap_refs(&["sym", "abb"], &|v| (!ids.contains(&v)).then_some(v));
            }
            let n = sec.records().count();
            sec.set_count(n);
        }
        if let Some(sec) = std::sync::Arc::make_mut(&mut self.main).section_mut("CABINET") {
            for r in sec.records_mut() {
                let before = r.lines.len();
                r.lines.retain(|l| !(l.key() == b"sym" && l.value_str().trim().parse::<i64>().map(|v| ids.contains(&v)).unwrap_or(false)));
                let removed = before - r.lines.len();
                if removed > 0 {
                    if let Some(c) = r.get_str("cnt").and_then(|s| s.trim().parse::<i64>().ok()) {
                        r.set("cnt", &(c - removed as i64).max(0).to_string());
                    }
                }
            }
        }
        self.main_modified = true;
    }

    /// Finds a Ken (device tag) by text, kind family and location, or creates one.
    pub fn intern_ken(&mut self, txt: &str, kind: &str, anl: &str, ort: &str) -> i64 {
        // Same tag text + location = same device (coil and its contacts share
        // one Ken although their kinds differ). Only devices without own tag
        // (external, "+Ort" only) are told apart by their kind.
        let family = ken_family(kind);
        for r in self.kens() {
            if r.get_str("txt").unwrap_or_default() == txt
                && r.get_str("anl").unwrap_or_default() == anl
                && r.get_str("ort").unwrap_or_default() == ort
                && (!txt.is_empty() || r.get_str("kind").map(|k| ken_family(&k) == family).unwrap_or(true))
            {
                return rec_index(r);
            }
        }
        let idx = self.kens().map(rec_index).max().unwrap_or(0) + 1;
        let mut r = Record::new(format!("Ken {idx}"));
        r.lines.push(Line::new("used 0"));
        r.lines.push(Line::new(format!("kind {kind}")));
        let (_, num) = split_tag(txt);
        r.lines.push(Line::new(format!("num {}", num.unwrap_or(1))));
        if !anl.is_empty() {
            r.lines.push(Line::new(format!("anl {anl}")));
        }
        if !ort.is_empty() {
            r.lines.push(Line::new(format!("ort {ort}")));
        }
        if !txt.is_empty() {
            r.lines.push(Line::new(format!("txt {txt}")));
        }
        let sec = std::sync::Arc::make_mut(&mut self.main).section_or_insert("KENNZEICHEN", Some("SYMBOLS"));
        sec.entries.push(Entry::Record(r));
        let n = sec.records().count();
        sec.set_count(n);
        self.main_modified = true;
        idx
    }

    /// Changes `used` of one Ken by `d`. Counts are adjusted, never
    /// recomputed: EWF's values also include uses outside SYMBOLS.
    pub fn ken_used_delta(&mut self, ken: i64, d: i64) {
        if let Some(sec) = std::sync::Arc::make_mut(&mut self.main).section_mut("KENNZEICHEN") {
            for r in sec.records_mut() {
                if rec_index(r) == ken {
                    let u = r.get_str("used").and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(0);
                    r.set("used", &(u + d).max(0).to_string());
                }
            }
        }
        self.main_modified = true;
    }

    /// Changes the usage count of an article type by `d` (adds the type if new).
    pub fn type_cnt_delta(&mut self, typ: &str, d: i64) {
        let typ = typ.trim();
        if typ.is_empty() {
            return;
        }
        let sec = std::sync::Arc::make_mut(&mut self.main).section_or_insert("TYPES", Some("KENNZEICHEN"));
        for r in sec.records_mut() {
            if r.get_str("typ").map(|t| t.trim() == typ).unwrap_or(false) {
                let c = r.get_str("cnt").and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(0);
                r.set("cnt", &(c + d).max(0).to_string());
                self.main_modified = true;
                return;
            }
        }
        if d > 0 {
            let n = sec.records().count() + 1;
            let mut r = Record::new(format!("Typ {n}"));
            r.lines.push(Line::new(format!("cnt {d}")));
            r.lines.push(Line::new(format!("typ {typ}")));
            sec.entries.push(Entry::Record(r));
            sec.set_count(n);
        }
        self.main_modified = true;
    }

    /// Adds a page to PAGES (sorted by num) and returns its Pge index.
    pub fn add_page(&mut self, num: i64, fmt: &str, txt: &str, anl: &str, ort: &str, today: &str) -> i64 {
        let idx = self.pages.iter().map(|p| p.index).max().unwrap_or(0) + 1;
        let mut r = Record::new(format!("Pge {idx}"));
        for (k, v) in [("num", num.to_string()), ("idx", "-".into()), ("fmt", fmt.into()), ("cre", today.into()), ("mod", today.into()), ("anl", anl.into()), ("ort", ort.into()), ("txt", txt.into())]
        {
            if !v.is_empty() {
                r.lines.push(Line::new(format!("{k} {v}")));
            }
        }
        let sec = std::sync::Arc::make_mut(&mut self.main).section_or_insert("PAGES", Some("TYPES"));
        sec.entries.push(Entry::Record(r));
        let n = sec.records().count();
        sec.set_count(n);
        self.main_modified = true;
        self.reload_pages();
        idx
    }

    pub fn set_page_field(&mut self, index: i64, key: &str, value: &str) {
        if let Some(sec) = std::sync::Arc::make_mut(&mut self.main).section_mut("PAGES") {
            for r in sec.records_mut() {
                if rec_index(r) == index {
                    r.set_ordered(key, value, PGE_ORDER);
                }
            }
        }
        self.main_modified = true;
        self.reload_pages();
    }

    pub fn save_main(&mut self) -> std::io::Result<()> {
        if !self.main_modified {
            return Ok(());
        }
        let mut raw = (*self.main).clone();
        raw.clear_tail();
        write_atomic(&self.dir.join("main.ewm"), &raw.to_bytes())?;
        self.main_modified = false;
        Ok(())
    }

    /// Consistency check of pages against main.ewm. Returns findings.
    pub fn check(&self) -> Vec<String> {
        self.check_with(&|n| self.load_page(n).ok().map(std::borrow::Cow::Owned))
    }

    /// Like [`check`](Self::check), but takes the page documents from `doc_of`
    /// (e.g. the unsaved pages of an editing session).
    pub fn check_with<'a>(&self, doc_of: &dyn Fn(i64) -> Option<std::borrow::Cow<'a, Doc>>) -> Vec<String> {
        let mut out = Vec::new();
        // one lookup table instead of a search through all Sym records per device
        let syms: HashMap<i64, &Record> = self.symbols().map(|r| (rec_index(r), r)).collect();
        for pg in &self.pages {
            let Some(doc) = doc_of(pg.num) else {
                out.push(format!("Blatt {}: Datei {} fehlt", pg.num, page_file_name(pg.num)));
                continue;
            };
            let ph = Project::paper_height(&doc);
            for o in &doc.objects {
                if o.raw_kind() != "Symb" {
                    continue;
                }
                // sym 0: unregistered blocks (cross reference blocks), as EWF writes them
                let Some(id) = o.raw_int("sym").filter(|s| *s > 0) else { continue };
                let Some(s) = syms.get(&id).copied() else {
                    out.push(format!("Blatt {}: Symb sym {} fehlt in main.ewm", pg.num, id));
                    continue;
                };
                let spge = s.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok());
                if spge != Some(pg.index) {
                    out.push(format!("Blatt {}: Sym {} pge {:?} != {}", pg.num, id, spge, pg.index));
                }
                if let (Some(a), Some(b)) = (o.raw_nums("pt"), s.get("pt").map(|l| parse_nums(l.value()))) {
                    if a.len() >= 2 && b.len() >= 2 && ((a[0] - b[0]).abs() > 0.01 || (ph - a[1] - b[1]).abs() > 0.01) {
                        out.push(format!("Blatt {}: Sym {} pt Seite {} / main {}", pg.num, id, fmt_nums(&a), fmt_nums(&b)));
                    }
                }
            }
        }
        out
    }
}

/// Key order of `Pge` records as EWF writes them.
pub const PGE_ORDER: &[&str] = &["num", "idx", "fmt", "cre", "mod", "anl", "ort", "txt"];
/// Key order of `Sym` records.
pub const SYM_ORDER: &[&str] =
    &["sign", "kind", "lage", "pt", "pge", "sym", "ken", "typ", "txt", "tx1", "tx2", "tx3", "tx4", "tx5", "tx6", "tx7", "tx8", "tx9", "name", "ans", "kle", "abb", "que", "box"];

/// Datensatz `i` eines Abschnitts. Die Datensätze stehen nach Nummer (EWF schreibt sie so, neue kommen mit der
/// nächsten Nummer hinten dazu): erst binär suchen, das ist bei 3500 Symbolen und Aufrufen in Schleifen entscheidend;
/// findet das nichts (Liste nicht sortiert), wie früher der Reihe nach.
fn find_record(sec: &crate::raw::Section, i: i64) -> Option<&Record> {
    let e = &sec.entries;
    let (mut lo, mut hi) = (0usize, e.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let Some((m, r)) = e[mid..hi].iter().enumerate().find_map(|(k, x)| if let Entry::Record(r) = x { Some((mid + k, r)) } else { None }) else {
            hi = mid;
            continue;
        };
        match rec_index(r).cmp(&i) {
            std::cmp::Ordering::Equal => return Some(r),
            std::cmp::Ordering::Less => lo = m + 1,
            std::cmp::Ordering::Greater => hi = mid,
        }
    }
    sec.records().find(|r| rec_index(r) == i)
}

pub fn rec_index(r: &Record) -> i64 {
    r.head_value().trim().parse().unwrap_or(0)
}

/// Kind family for tag matching (`MGer_M` and `mKon_K` share letter K...).
fn ken_family(kind: &str) -> String {
    kind.rsplit('_').next().unwrap_or(kind).to_string()
}

/// Splits a tag like "K12" into ("K", Some(12)).
pub fn split_tag(t: &str) -> (String, Option<i64>) {
    let t = t.trim_start_matches(['-', '=', '+']);
    // Blattnummer vorne („101M2“ nach Pfad, „123K1“ nach Blatt): Buchstabe und Nummer stehen dahinter
    let lead = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    let t = if lead > 0 && t[lead..].starts_with(|c: char| c.is_alphabetic()) { &t[lead..] } else { t };
    let pos = t.find(|c: char| c.is_ascii_digit()).unwrap_or(t.len());
    let (a, b) = t.split_at(pos);
    let digits: String = b.chars().take_while(|c| c.is_ascii_digit()).collect();
    (a.to_string(), digits.parse().ok())
}
