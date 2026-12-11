//! Contents of EWF list objects (`Obj List`).
//!
//! A list stores its layout (columns, widths, titles, styles) and one
//! `row <value>` per line; EWF looks the cell texts up when it draws
//! the list. What a row value means depends on the list kind:
//!
//! | kind              | row value      | columns                         |
//! |-------------------|----------------|---------------------------------|
//! | `Pge_box_col`     | page number    | `pge_num idx cre mod anl ort txt`|
//! | `Stk_box_col`     | `Typ` index    | `stk_cnt art_typ art_bez …`     |
//! | `Kle_box_col_row` | `Kle` index    | `kab_* ext_* kle_* int_*`       |
//! | `Kab_box_col_row` | `Sym` id       | `ger_ken ger_lge ger_ort …`     |
//!
//! `row 0` is an empty line. Verified against EWF's own PDF previews
//! of the sample project (pages 2, 20, 21, 22).

use crate::library::Article;
use crate::project::{rec_index, Project};
use crate::raw::Record;
use std::collections::HashMap;

/// One entry of the cabinet device list (`CABINET` section).
#[derive(Clone, Debug, Default)]
pub struct CabItem {
    /// `break` entry (no device)
    pub brk: bool,
    /// main device (`M…`), not a sub symbol (`m…`)
    pub master: bool,
    pub tag: String,
    pub typ: String,
    /// article size in mm (0 = unknown)
    pub w: f64,
    pub h: f64,
    /// mounting code of the article (`A-B`, `A-FC`, …)
    pub montage: String,
    /// id of the article's cabinet picture (`ESK003`)
    pub picture: Option<String>,
    /// the list entry (Sym) and the main device it belongs to
    pub sym: kxmodel::PlacementId,
    pub master_sym: kxmodel::PlacementId,
}

/// Provides cell texts for list objects.
pub trait ListSource {
    fn cell(&self, kind: &str, row: i64, col: &str) -> Option<String>;
    /// Device list of a cabinet (`ort`), in the order of the project.
    fn cabinet_items(&self, _ort: &str) -> Vec<CabItem> {
        vec![]
    }
    /// Library symbol by its id (`ESA003`).
    fn symbol_by_sign(&self, _sign: &str) -> Option<crate::library::SymbolFile> {
        None
    }
    /// `sign` of a device of the project.
    fn sign_of_sym(&self, _sym: i64) -> Option<String> {
        None
    }
}

/// No project data: lists show only their grid and titles.
impl ListSource for () {
    fn cell(&self, _: &str, _: i64, _: &str) -> Option<String> {
        None
    }
}

/// Sucht ein Symbol der Bibliothek nach seiner Kennung.
type SymbolLookup<'a> = dyn Fn(&str) -> Option<crate::library::SymbolFile> + 'a;

/// List data of a project (optionally with manufacturer article data).
pub struct ProjectLists<'a> {
    p: &'a Project,
    articles: HashMap<String, &'a Article>,
    pages: HashMap<i64, Record>,
    types: Vec<(i64, String)>,
    kles: HashMap<i64, Record>,
    cores: HashMap<i64, usize>,
    symbols: Option<&'a SymbolLookup<'a>>,
    /// article data stored in the project (`TYPES`: wid, hig, sym, mon …) by type
    type_recs: HashMap<String, Record>,
    /// links of the terminals traced from the wiring, by terminal Sym id; they take the place of the stored ones
    links: Option<&'a HashMap<i64, crate::session::TerminalLinks>>,
}

fn date(iso: &str) -> String {
    let p: Vec<&str> = iso.trim().split('-').collect();
    if p.len() == 3 {
        format!("{}.{}.{}", p[2], p[1], p[0])
    } else {
        iso.to_string()
    }
}

impl<'a> ProjectLists<'a> {
    pub fn new(p: &'a Project, articles: &'a [Article]) -> ProjectLists<'a> {
        let pages = p.main.section("PAGES").map(|s| s.records().filter_map(|r| Some((r.get_str("num")?.trim().parse().ok()?, r.clone()))).collect()).unwrap_or_default();
        let types = p
            .main
            .section("TYPES")
            .map(|s| s.records().map(|r| (r.get_str("cnt").and_then(|v| v.trim().parse().ok()).unwrap_or(0), r.get_str("typ").unwrap_or_default().trim().to_string())).collect())
            .unwrap_or_default();
        let type_recs = p.main.section("TYPES").map(|s| s.records().filter_map(|r| Some((r.get_str("typ")?.trim().to_string(), r.clone()))).collect()).unwrap_or_default();
        let kles = p.main.section("KLEMMEN").map(|s| s.records().map(|r| (rec_index(r), r.clone())).collect()).unwrap_or_default();
        let mut cores: HashMap<i64, usize> = HashMap::new();
        for s in p.symbols() {
            if let Some(k) = s.get_str("ken").and_then(|v| v.trim().parse().ok()) {
                *cores.entry(k).or_default() += 1;
            }
        }
        ProjectLists { p, articles: articles.iter().map(|a| (a.typ.clone(), a)).collect(), pages, types, kles, cores, symbols: None, type_recs, links: None }
    }

    /// The terminal plan shows the targets and cores of the wiring as drawn now (`Session::terminal_links`), not those
    /// stored by the last rebuild; a terminal without a traced result keeps the stored ones, as the rebuild does.
    pub fn with_terminal_links(mut self, links: &'a HashMap<i64, crate::session::TerminalLinks>) -> Self {
        self.links = Some(links);
        self
    }

    /// Lets the lists find library symbols (cabinet view pictures).
    pub fn with_symbols(mut self, f: &'a dyn Fn(&str) -> Option<crate::library::SymbolFile>) -> Self {
        self.symbols = Some(f);
        self
    }

    fn ken_of(&self, sym: &Record) -> Option<&Record> {
        self.p.ken(sym.get_str("ken")?.trim().parse().ok()?)
    }

    /// Full designation as in lists: "=Anlage-K1" (external: "+Ort").
    fn full_tag(&self, sym: &Record) -> String {
        let Some(k) = self.ken_of(sym) else { return String::new() };
        let anl = k.get_str("anl").unwrap_or_default();
        let txt = k.get_str("txt").unwrap_or_default();
        if txt.is_empty() {
            return k.get_str("ort").map(|o| format!("+{o}")).unwrap_or_default();
        }
        if anl.is_empty() {
            format!("-{txt}")
        } else {
            format!("={anl}-{txt}")
        }
    }

    fn ort(&self, sym: &Record) -> String {
        self.ken_of(sym).and_then(|k| k.get_str("ort")).filter(|o| !o.is_empty()).map(|o| format!("+{o}")).unwrap_or_default()
    }

    /// `(Sym, connection index)` of a KLEMMEN line (`kle|kab|ext|int S c`).
    fn kle_ref(&self, kle: &Record, key: &str) -> Option<(Record, usize)> {
        if let Some(l) = self.links.and_then(|m| m.get(&(*crate::num::parse_nums(kle.get("kle")?.value()).first()? as i64))) {
            let traced = match key {
                "kab" => l.kab,
                "ext" => l.ext,
                "int" => l.int,
                _ => None,
            };
            if matches!(key, "kab" | "ext" | "int") {
                let (sym, c) = traced?;
                return Some((self.p.sym(sym)?.clone(), c));
            }
        }
        let v = crate::num::parse_nums(kle.get(key)?.value());
        let s = self.p.sym(*v.first()? as i64)?.clone();
        Some((s, v.get(1).copied().unwrap_or(0.0) as usize))
    }

    fn ans(sym: &Record, i: usize) -> String {
        sym.get_all("ans").nth(i).map(|l| l.value_str()).unwrap_or_default()
    }

    fn article_field(&self, typ: &str, names: &[&str]) -> String {
        let Some(a) = self.articles.get(typ) else { return String::new() };
        a.fields.iter().find(|(k, _)| names.iter().any(|n| k.eq_ignore_ascii_case(n))).map(|(_, v)| v.clone()).unwrap_or_default()
    }

    fn device(&self, s: &Record, col: &str) -> Option<String> {
        Some(match col {
            "ger_ken" => self.full_tag(s),
            "ger_lge" => s.get_str("lage").unwrap_or_default(),
            "ger_ort" | "ext_ort" => self.ort(s),
            "ger_ver" => self.cores.get(&s.get_str("ken")?.trim().parse().ok()?).map(|n| n.to_string()).unwrap_or_default(),
            "ger_txt" => s.get_str("txt").unwrap_or_default(),
            "ger_typ" => s.get_str("typ").unwrap_or_default(),
            "ger_nam" => s.get_str("name").unwrap_or_default(),
            _ => String::new(),
        })
    }
}

impl ListSource for ProjectLists<'_> {
    fn symbol_by_sign(&self, sign: &str) -> Option<crate::library::SymbolFile> {
        (self.symbols?)(sign)
    }

    fn sign_of_sym(&self, sym: i64) -> Option<String> {
        self.p.sym(sym)?.get_str("sign").map(|s| s.trim().to_string())
    }

    fn cabinet_items(&self, ort: &str) -> Vec<CabItem> {
        let Some(sec) = self.p.main.section("CABINET") else { return vec![] };
        let Some(bx) = sec.records().find(|r| r.head_value().trim() == ort) else { return vec![] };
        let mut out = Vec::new();
        for l in bx.lines.iter().filter(|l| l.key() == b"sym") {
            let v = l.value_str();
            let Ok(id) = v.trim().parse::<i64>() else {
                out.push(CabItem { brk: true, ..Default::default() });
                continue;
            };
            let Some(s) = self.p.sym(id) else { continue };
            let typ = s.get_str("typ").unwrap_or_default().trim().to_string();
            let tag = self.ken_of(s).and_then(|k| k.get_str("txt")).unwrap_or_default().trim().to_string();
            // EWF draws what the project itself knows about the type
            // (`TYPES`); the article files are used only for types the project lacks
            let rec = self.type_recs.get(&typ);
            let from = |key: &str, col: &str| match rec {
                Some(r) => r.get_str(key).unwrap_or_default(),
                None => self.article_field(&typ, &[col]),
            };
            let num = |key: &str, col: &str| from(key, col).trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
            let pic = from("sym", "Symbol");
            out.push(CabItem {
                brk: false,
                master: s.get_str("kind").map(|k| k.trim().starts_with('M')).unwrap_or(false),
                tag,
                w: num("wid", "B [mm]"),
                h: num("hig", "H [mm]"),
                montage: from("mon", "Montage").trim().to_string(),
                picture: Some(pic.trim().to_string()).filter(|p| !p.is_empty()),
                sym: crate::devices::placement_id(id),
                master_sym: crate::devices::placement_id(crate::session::xref::master_of(s).unwrap_or(id)),
                typ,
            });
        }
        out
    }

    fn cell(&self, kind: &str, row: i64, col: &str) -> Option<String> {
        let family = kind.split('_').next().unwrap_or("");
        match family {
            "Pge" => {
                if col == "pge_num" {
                    return Some(row.to_string());
                }
                let r = self.pages.get(&row)?;
                let g = |k: &str| r.get_str(k).unwrap_or_default();
                Some(match col {
                    "pge_idx" => g("idx"),
                    "pge_cre" => date(&g("cre")),
                    "pge_mod" => date(&g("mod")),
                    "pge_anl" => Some(g("anl")).filter(|s| !s.is_empty()).map(|s| format!("={s}")).unwrap_or_default(),
                    "pge_ort" => Some(g("ort")).filter(|s| !s.is_empty()).map(|s| format!("+{s}")).unwrap_or_default(),
                    "pge_txt" => g("txt"),
                    "pge_fmt" => g("fmt"),
                    _ => String::new(),
                })
            }
            "Stk" => {
                let (cnt, typ) = self.types.get((row - 1).max(0) as usize).filter(|_| row > 0)?;
                Some(match col {
                    "stk_cnt" => cnt.to_string(),
                    "art_typ" => typ.clone(),
                    "art_bez" => self.article_field(typ, &["Bezeichnung"]),
                    "art_num" => self.article_field(typ, &["Nummer"]),
                    "art_eno" => self.article_field(typ, &["E-No"]),
                    "art_pow" => self.article_field(typ, &["Leistung P"]),
                    "art_amp" => self.article_field(typ, &["Strom I"]),
                    "art_vol" => self.article_field(typ, &["Spannung U"]),
                    "art_qmm" => self.article_field(typ, &["Querschnitt"]),
                    "art_her" => self.article_field(typ, &["Hersteller"]),
                    "art_lie" => self.article_field(typ, &["Lieferant"]),
                    "art_pri" => self.article_field(typ, &["Preis"]),
                    _ => String::new(),
                })
            }
            "Kle" => {
                let k = self.kles.get(&row)?;
                let (part, what) = col.split_once('_')?;
                let (s, c) = self.kle_ref(k, part)?;
                Some(match what {
                    "ken" => self.full_tag(&s),
                    "ans" => Self::ans(&s, c),
                    "lge" => s.get_str("lage").unwrap_or_default(),
                    "ort" => self.ort(&s),
                    "typ" => s.get_str("typ").unwrap_or_default(),
                    _ => String::new(),
                })
            }
            _ => {
                // device-like lists (cables, devices …): row = Sym id
                let s = self.p.sym(row)?;
                self.device(s, col)
            }
        }
    }
}
