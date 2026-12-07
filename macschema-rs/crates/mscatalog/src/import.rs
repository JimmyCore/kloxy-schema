//! Import of product lists (CSV or tab file, e.g. saved from Excel) into the catalog.
//!
//! Two steps, so nothing is written by surprise:
//! 1. [`plan`] reads the table and says per row what would happen (new, changed, unchanged, skipped and why),
//! 2. [`apply`] saves the new and changed products.
//!
//! * Columns are found by their names (`Hersteller`, `Typ`, `Preis` …, see [`auto_mapping`]).
//!   Columns that match a parameter of the row's aggregate type (`Leistung`, `Nennstrom` …) become technical data.
//! * The aggregate type comes from a column (`Aggregat`, AKS code) or from `default_code`. Rows without one are
//!   electrical articles (contactor, terminal): the catalog is the company's whole article master.
//! * A product is identified by maker + type (`prod.grundfos-magna3-32-80`); a row without maker finds the product of
//!   the same type. Importing the same list again changes nothing, an updated price list updates the prices (with the
//!   date of the list). **Empty cells never delete anything.**

use crate::model::*;
use crate::store::{Author, Catalog};
use std::collections::BTreeMap;

/// Rows and columns of a file, all cells trimmed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// row number in the file of each data row (header = its own row); empty when unknown
    pub lines: Vec<usize>,
}

/// Bytes → text: UTF-8 (with or without BOM), UTF-16 with BOM, otherwise Windows-1252 (Excel "CSV" on Windows).
pub fn decode_text(b: &[u8]) -> String {
    if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) {
        return String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
    }
    if let Some(r) = b.strip_prefix(&[0xFE, 0xFF]) {
        return String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>());
    }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| cp1252(c)).collect(),
    }
}

fn cp1252(c: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', //
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match c {
        0x80..=0x9F => HIGH[(c - 0x80) as usize],
        _ => c as char,
    }
}

/// Splits text into a table. Delimiter (tab, `;` or `,`) is the one most often found in a line of the top 30;
/// `"…"` quoting with `""` inside and line breaks inside quotes are understood. Empty rows are dropped.
/// The first non-empty row is the header.
pub fn parse_table(text: &str) -> Table {
    let rows = parse_rows(text);
    let first = rows.iter().position(|r| r.iter().any(|c| !c.is_empty())).unwrap_or(0);
    Table::from_rows(rows, first)
}

/// Like [`parse_table`], all rows without choosing a header (empty rows stay, so row numbers match the file).
pub fn parse_rows(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    // a title line above the header has no delimiter: look at more than the first line
    let top: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(30).collect();
    let count = |d: char| {
        top.iter()
            .map(|line| {
                let mut inq = false;
                line.chars()
                    .filter(|&c| {
                        if c == '"' {
                            inq = !inq;
                        }
                        c == d && !inq
                    })
                    .count()
            })
            .max()
            .unwrap_or(0)
    };
    let delim = [('\t', count('\t')), (';', count(';')), (',', count(','))].into_iter().max_by_key(|&(d, n)| (n, d == '\t', d == ';')).map(|(d, _)| d).unwrap_or(';');
    let mut rows: Vec<Vec<String>> = Vec::new();
    let (mut row, mut cell, mut inq) = (Vec::<String>::new(), String::new(), false);
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if inq && it.peek() == Some(&'"') => {
                cell.push('"');
                it.next();
            }
            '"' => inq = !inq,
            c if c == delim && !inq => row.push(std::mem::take(&mut cell).trim().to_string()),
            '\r' if !inq => {}
            '\n' if !inq => {
                row.push(std::mem::take(&mut cell).trim().to_string());
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell.trim().to_string());
        rows.push(row);
    }
    rows
}

impl Table {
    /// Row `header` (0-based) is the header; rows above it are dropped (title lines of a price list), empty rows too.
    pub fn from_rows(mut rows: Vec<Vec<String>>, header: usize) -> Table {
        if header >= rows.len() {
            return Table::default();
        }
        let rest = rows.split_off(header + 1);
        let headers = rows.pop().unwrap_or_default();
        let mut t = Table { headers, ..Table::default() };
        for (i, r) in rest.into_iter().enumerate() {
            if r.iter().any(|c| !c.is_empty()) {
                t.rows.push(r);
                t.lines.push(header + 2 + i);
            }
        }
        t
    }

    /// Row number in the file (1-based, as a spreadsheet shows it) of data row `n`.
    pub fn line(&self, n: usize) -> usize {
        self.lines.get(n).copied().unwrap_or(n + 2)
    }
}

/// Whether a column title names the parameter (by key or label; case, umlauts and units in brackets ignored).
pub fn header_matches(header: &str, p: &ParamDef) -> bool {
    let nh = norm(header);
    !nh.is_empty() && (norm(&p.key) == nh || norm(&p.label) == nh)
}

/// The header row of a list: the first of the top 30 rows with maker and type columns, else the first with at least
/// two recognised columns, else the first non-empty row.
pub fn guess_header(rows: &[Vec<String>]) -> usize {
    let top = rows.iter().take(30).enumerate();
    let both = |r: &Vec<String>| {
        let m = auto_mapping(r);
        m.fields.values().any(|f| *f == Field::Maker) && m.fields.values().any(|f| *f == Field::Typ)
    };
    top.clone()
        .find(|(_, r)| both(r))
        .or_else(|| top.clone().find(|(_, r)| auto_mapping(r).fields.len() >= 2))
        .or_else(|| top.clone().find(|(_, r)| r.iter().any(|c| !c.is_empty())))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

/// One sheet of a file to import from (a CSV file has one, named after the file).
pub use crate::xlsx::Sheet;

/// Reads a list file: `.xlsx`/`.xlsm` (all sheets) or text (`.csv`, `.txt`, `.tsv`, anything else).
pub fn read_sheets(file_name: &str, bytes: &[u8]) -> Result<Vec<Sheet>, String> {
    let lower = file_name.to_lowercase();
    if lower.ends_with(".xls") {
        return Err("Alte Excel-Dateien (.xls) lassen sich nicht lesen. In Excel als .xlsx oder als CSV speichern.".into());
    }
    if lower.ends_with(".xlsx") || lower.ends_with(".xlsm") || bytes.starts_with(&[b'P', b'K', 3, 4]) {
        return crate::xlsx::read(bytes);
    }
    let stem = std::path::Path::new(file_name).file_stem().and_then(|s| s.to_str()).unwrap_or(file_name).to_string();
    Ok(vec![Sheet { name: stem, rows: parse_rows(&decode_text(bytes)) }])
}

/// "1'250.50", "1.250,50", "12,5", "CHF 1 250.–" → number. `None` when there is no number in the text.
pub fn parse_number(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
    // "212.-" / "212.–": the dash after the point means "no cents"; a leading minus is a sign and stays
    let t = t.trim_end_matches(['.', ',', '-']).trim_start_matches(['.', ',']);
    if t.is_empty() {
        return None;
    }
    let (dots, commas) = (t.matches('.').count(), t.matches(',').count());
    let t = if dots > 0 && commas > 0 {
        // both: the last one is the decimal separator, the other one groups thousands
        let (dec, group) = if t.rfind('.') > t.rfind(',') { ('.', ',') } else { (',', '.') };
        t.replace(group, "").replace(dec, ".")
    } else if commas > 0 {
        if commas == 1 {
            t.replace(',', ".")
        } else {
            t.replace(',', "")
        }
    } else if dots > 1 {
        t.replace('.', "")
    } else {
        t.to_string()
    };
    t.parse().ok()
}

/// What a column holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Maker,
    Typ,
    ArticleNo,
    Price,
    Supplier,
    Etim,
    Datasheet,
    /// AKS code of the aggregate type
    AggregateCode,
    /// designation
    Name,
    /// article group (`K3L-10`)
    Group,
    /// remark
    Note,
}

impl Field {
    pub const ALL: [Field; 11] =
        [Field::Maker, Field::Typ, Field::AggregateCode, Field::ArticleNo, Field::Name, Field::Group, Field::Price, Field::Supplier, Field::Etim, Field::Datasheet, Field::Note];

    pub fn label(self) -> &'static str {
        match self {
            Field::Maker => "Hersteller",
            Field::Typ => "Typ",
            Field::ArticleNo => "Artikel-Nr.",
            Field::Price => "Preis",
            Field::Supplier => "Lieferant",
            Field::Etim => "ETIM-Klasse",
            Field::Datasheet => "Datenblatt",
            Field::AggregateCode => "Aggregat (AKS-Code)",
            Field::Name => "Bezeichnung",
            Field::Group => "Artikelgruppe",
            Field::Note => "Bemerkung",
        }
    }
}

/// Column index → field. Columns that are not listed may still become technical data (see module text).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mapping {
    pub fields: BTreeMap<usize, Field>,
    /// column → parameter key, chosen by hand (a column "P2 [kW]" for the parameter "Leistung");
    /// used for rows whose type has that parameter
    pub params: BTreeMap<usize, String>,
    /// columns that are neither a field nor technical data, even when named like a parameter
    pub skip: std::collections::BTreeSet<usize>,
}

impl Mapping {
    /// Parameter that column `i` fills for rows of type `ty`: chosen by hand, else by its name.
    pub fn param_of<'t>(&self, i: usize, header: &str, ty: &'t AggregateType) -> Option<&'t ParamDef> {
        if self.fields.contains_key(&i) || self.skip.contains(&i) {
            return None;
        }
        match self.params.get(&i) {
            Some(k) => ty.params.iter().find(|p| &p.key == k),
            None => ty.params.iter().find(|p| header_matches(header, p)),
        }
    }
}

/// Header text for comparison: lower case, umlauts spelled out, units in brackets and everything but letters/digits removed.
fn norm(h: &str) -> String {
    let h = h.split(['(', '[']).next().unwrap_or(h).to_lowercase();
    h.chars()
        .flat_map(|c| match c {
            'ä' => "ae".chars().collect::<Vec<_>>(),
            'ö' => "oe".chars().collect(),
            'ü' => "ue".chars().collect(),
            'ß' => "ss".chars().collect(),
            c if c.is_alphanumeric() => vec![c],
            _ => vec![],
        })
        .collect()
}

/// Column mappings chosen by hand, by header (`<catalog>/import-spalten.json`): a supplier's next price list with the same
/// header is read the same way. Values are the keys of the import dialog (`typ`, `preis`, `skip` …).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MappingMemory {
    pub by_header: BTreeMap<String, BTreeMap<usize, String>>,
}

const MEMORY_FILE: &str = "import-spalten.json";

impl MappingMemory {
    /// The header as a key: normalized titles, so case and units do not matter.
    pub fn signature(headers: &[String]) -> String {
        headers.iter().map(|h| norm(h)).collect::<Vec<_>>().join("|")
    }

    pub fn load(dir: &std::path::Path) -> MappingMemory {
        std::fs::read_to_string(dir.join(MEMORY_FILE)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn get(&self, headers: &[String]) -> Option<&BTreeMap<usize, String>> {
        self.by_header.get(&Self::signature(headers))
    }

    /// Remembers the mapping for this header and saves the file (through a temporary file).
    pub fn remember(dir: &std::path::Path, headers: &[String], columns: BTreeMap<usize, String>) -> Result<(), String> {
        let mut m = Self::load(dir);
        m.by_header.insert(Self::signature(headers), columns);
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
        let tmp = dir.join(format!("{MEMORY_FILE}.tmp"));
        let json = serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, json).map_err(|e| format!("Zuordnung nicht speicherbar: {e}"))?;
        std::fs::rename(&tmp, dir.join(MEMORY_FILE)).map_err(|e| format!("Zuordnung nicht speicherbar: {e}"))
    }
}

/// Finds the columns by their names.
pub fn auto_mapping(headers: &[String]) -> Mapping {
    let mut m = Mapping::default();
    for (i, h) in headers.iter().enumerate() {
        let n = norm(h);
        let is = |names: &[&str]| names.contains(&n.as_str());
        let f = if is(&["hersteller", "fabrikat", "marke", "maker", "manufacturer"]) {
            Field::Maker
        } else if is(&["typ", "type", "typenbezeichnung", "typenbez", "modell", "produkt", "artikeltyp", "artikel"]) {
            Field::Typ
        } else if is(&["artikelnummer", "artikelnr", "artnr", "bestellnummer", "bestellnr", "nummer", "eno", "enr", "materialnummer", "matnr", "sachnummer"]) {
            Field::ArticleNo
        } else if (n.contains("preis") && !["einheit", "gruppe", "basis", "datum", "stand"].iter().any(|x| n.contains(x))) || is(&["price", "netto", "brutto"]) {
            Field::Price
        } else if is(&["lieferant", "supplier", "haendler", "grosshaendler"]) {
            Field::Supplier
        } else if n.starts_with("etim") {
            Field::Etim
        } else if is(&["datenblatt", "datasheet", "link", "url"]) {
            Field::Datasheet
        } else if is(&["aggregat", "aggregatcode", "aks", "akscode", "code", "aggregattyp"]) {
            Field::AggregateCode
        } else if is(&["bezeichnung", "artikelbezeichnung", "beschreibung", "kurztext", "name", "description", "designation"]) {
            Field::Name
        } else if is(&["artikelgruppe", "gruppe", "warengruppe", "group"]) {
            Field::Group
        } else if is(&["bemerkung", "notiz", "kommentar", "note", "remark"]) {
            Field::Note
        } else {
            continue;
        };
        // the first column of a kind wins
        if !m.fields.values().any(|v| *v == f) {
            m.fields.insert(i, f);
        }
    }
    m
}

#[derive(Clone, Debug, Default)]
pub struct ImportOptions {
    pub mapping: Mapping,
    /// AKS code for rows that give none (or all rows, when there is no code column); without one such rows are
    /// electrical articles
    pub default_code: Option<String>,
    /// date of the price list (`2026-12-05`): new prices carry it
    pub price_date: Option<String>,
}

/// What would happen to one row.
#[derive(Clone, Debug, PartialEq)]
pub enum RowOutcome {
    New {
        row: usize,
        product: Product,
    },
    /// existing product, these fields change (`Preis`, `Lieferant` …)
    Changed {
        row: usize,
        product: Product,
        fields: Vec<String>,
    },
    Unchanged {
        row: usize,
        id: String,
    },
    Skipped {
        row: usize,
        reason: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportPlan {
    pub outcomes: Vec<RowOutcome>,
}

impl ImportPlan {
    /// (new, changed, unchanged, skipped)
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        let mut c = (0, 0, 0, 0);
        for o in &self.outcomes {
            match o {
                RowOutcome::New { .. } => c.0 += 1,
                RowOutcome::Changed { .. } => c.1 += 1,
                RowOutcome::Unchanged { .. } => c.2 += 1,
                RowOutcome::Skipped { .. } => c.3 += 1,
            }
        }
        c
    }
}

/// `Grundfos`, `Magna3 32-80` → `prod.grundfos-magna3-32-80`
pub fn product_id(maker: &str, typ: &str) -> String {
    let slug = |s: &str| {
        let mut out = String::new();
        for c in s.to_lowercase().chars() {
            match c {
                'ä' => out.push_str("ae"),
                'ö' => out.push_str("oe"),
                'ü' => out.push_str("ue"),
                'ß' => out.push_str("ss"),
                c if c.is_ascii_alphanumeric() => out.push(c),
                _ if !out.ends_with('-') && !out.is_empty() => out.push('-'),
                _ => {}
            }
        }
        out.trim_end_matches('-').to_string()
    };
    // an article without maker (company list): the type alone
    let mut id = if slug(maker).is_empty() { format!("prod.{}", slug(typ)) } else { format!("prod.{}-{}", slug(maker), slug(typ)) };
    id.truncate(64);
    id.trim_end_matches('-').to_string()
}

/// The product a row means: same id, else (row without maker) the only product of that type, else a product of that
/// type that has no maker yet (from the company list) and gets one now.
fn existing<'c>(cat: &'c Catalog, id: &str, maker: &str, typ: &str) -> Option<&'c Product> {
    if let Some(p) = cat.product(id) {
        return Some(p);
    }
    let same: Vec<&Product> = cat.products.iter().filter(|p| p.typ.trim().eq_ignore_ascii_case(typ)).collect();
    if maker.is_empty() {
        return if same.len() == 1 { Some(same[0]) } else { None };
    }
    same.into_iter().find(|p| p.maker.trim().is_empty())
}

/// Reads the table and says what an import would do. Writes nothing.
pub fn plan(cat: &Catalog, table: &Table, opt: &ImportOptions) -> ImportPlan {
    let col = |f: Field| opt.mapping.fields.iter().find(|(_, v)| **v == f).map(|(i, _)| *i);
    let cell = |r: &[String], f: Field| col(f).and_then(|i| r.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut out = ImportPlan::default();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (n, r) in table.rows.iter().enumerate() {
        let row = table.line(n); // as shown in a spreadsheet
        let skip = |reason: String| RowOutcome::Skipped { row, reason };
        let (maker, typ) = (cell(r, Field::Maker), cell(r, Field::Typ));
        if typ.is_empty() {
            out.outcomes.push(skip("Typ fehlt".into()));
            continue;
        }
        // without code: an electrical article (no aggregate type)
        let code = Some(cell(r, Field::AggregateCode).to_uppercase()).filter(|c| !c.is_empty()).or_else(|| opt.default_code.clone().map(|c| c.to_uppercase()).filter(|c| !c.is_empty()));
        let ty = match &code {
            None => None,
            Some(code) => match cat.type_for_code(code) {
                Some(t) => Some(t),
                None => {
                    out.outcomes.push(skip(format!("Aggregattyp „{code}“ gibt es im Katalog nicht")));
                    continue;
                }
            },
        };
        let ty_id = ty.map(|t| t.meta.id.clone()).unwrap_or_default();
        let old = existing(cat, &product_id(&maker, &typ), &maker, &typ);
        let id = old.map(|p| p.meta.id.clone()).unwrap_or_else(|| product_id(&maker, &typ));
        if !valid_id(&id) || id == "prod.-" {
            out.outcomes.push(skip(format!("aus „{maker} {typ}“ lässt sich keine Kennung bilden")));
            continue;
        }
        if let Some(first) = seen.get(&id) {
            out.outcomes.push(skip(format!("kommt schon in Zeile {first} vor")));
            continue;
        }
        let price_text = cell(r, Field::Price);
        let price = if price_text.is_empty() {
            None
        } else {
            match parse_number(&price_text) {
                Some(p) => Some(p),
                None => {
                    out.outcomes.push(skip(format!("Preis „{price_text}“ nicht lesbar")));
                    continue;
                }
            }
        };
        // technical data: columns chosen for a parameter, or named like one
        let mut data = BTreeMap::new();
        let mut bad = None;
        for (i, h) in table.headers.iter().enumerate() {
            let value = r.get(i).map(|s| s.trim()).unwrap_or("");
            if value.is_empty() {
                continue;
            }
            let Some(p) = ty.and_then(|ty| opt.mapping.param_of(i, h, ty)) else { continue };
            if p.choices.is_empty() {
                data.insert(p.key.clone(), value.to_string());
            } else if let Some(c) = p.choices.iter().find(|c| c.eq_ignore_ascii_case(value)) {
                data.insert(p.key.clone(), c.clone());
            } else {
                bad = Some(format!("{}: „{value}“ ist keine Auswahl ({})", p.label, p.choices.join(" / ")));
                break;
            }
        }
        if let Some(b) = bad {
            out.outcomes.push(skip(b));
            continue;
        }
        let (article_no, supplier, etim, datasheet) = (cell(r, Field::ArticleNo), cell(r, Field::Supplier), cell(r, Field::Etim), cell(r, Field::Datasheet));
        let (name, group, note) = (cell(r, Field::Name), cell(r, Field::Group), cell(r, Field::Note));
        let price_date = if price.is_some() { opt.price_date.clone().unwrap_or_default() } else { String::new() };
        seen.insert(id.clone(), row);
        match old {
            None => {
                let mut meta = Meta::new(&id);
                meta.status = Status::Draft;
                out.outcomes.push(RowOutcome::New {
                    row,
                    product: Product { meta, maker, typ, aggregate_type: ty_id, article_no, supplier, price, etim, datasheet, data, name, group, note, price_date, ..Default::default() },
                });
            }
            Some(old) => {
                let same_maker = maker.is_empty() || old.maker.trim().is_empty() || old.maker.to_lowercase() == maker.to_lowercase();
                if !same_maker || old.typ.to_lowercase() != typ.to_lowercase() {
                    out.outcomes.push(skip(format!("Kennung {id} gehört schon zu „{} {}“", old.maker, old.typ)));
                    continue;
                }
                // empty cells keep what is there
                let mut p = old.clone();
                let mut fields: Vec<String> = Vec::new();
                let mut set = |name: &str, changed: bool| {
                    if changed {
                        fields.push(name.to_string());
                    }
                };
                // a code changes the type; no code keeps it
                if !ty_id.is_empty() && p.aggregate_type != ty_id {
                    set("Aggregattyp", true);
                    p.aggregate_type = ty_id.clone();
                }
                for (label, new, cur) in [
                    ("Hersteller", &maker, &mut p.maker),
                    ("Artikelnummer", &article_no, &mut p.article_no),
                    ("Bezeichnung", &name, &mut p.name),
                    ("Artikelgruppe", &group, &mut p.group),
                    ("Lieferant", &supplier, &mut p.supplier),
                    ("ETIM", &etim, &mut p.etim),
                    ("Datenblatt", &datasheet, &mut p.datasheet),
                    ("Bemerkung", &note, &mut p.note),
                ] {
                    if !new.is_empty() && new != cur {
                        *cur = new.clone();
                        set(label, true);
                    }
                }
                if let Some(np) = price {
                    if p.price.map(|o| (o - np).abs() > 1e-9).unwrap_or(true) {
                        p.price = Some(np);
                        set("Preis", true);
                        if !price_date.is_empty() {
                            p.price_date = price_date.clone();
                        }
                    }
                }
                for (k, v) in data {
                    if p.data.get(&k) != Some(&v) {
                        let label = ty.and_then(|ty| ty.params.iter().find(|x| x.key == k)).map(|x| x.label.clone()).unwrap_or_else(|| k.clone());
                        p.data.insert(k, v);
                        set(&label, true);
                    }
                }
                if fields.is_empty() {
                    out.outcomes.push(RowOutcome::Unchanged { row, id });
                } else {
                    out.outcomes.push(RowOutcome::Changed { row, product: p, fields });
                }
            }
        }
    }
    out
}

/// What [`apply`] did.
#[derive(Debug, Default, PartialEq)]
pub struct Applied {
    pub added: usize,
    pub updated: usize,
    /// products that could not be saved (id, reason), e.g. somebody else saved the entry meanwhile
    pub failed: Vec<(String, String)>,
}

/// Saves the new and changed products of a plan. `source` (file name) goes into the change log.
pub fn apply(cat: &mut Catalog, plan: &ImportPlan, who: &Author, source: &str) -> Applied {
    let mut done = Applied::default();
    for o in &plan.outcomes {
        match o {
            RowOutcome::New { product, .. } => match cat.save_product(product.clone(), None, who, &format!("Import {source}")) {
                Ok(_) => done.added += 1,
                Err(e) => done.failed.push((product.meta.id.clone(), e.to_string())),
            },
            RowOutcome::Changed { product, fields, .. } => {
                let seen = product.meta.version;
                match cat.save_product(product.clone(), Some(seen), who, &format!("Import {source}: {}", fields.join(", "))) {
                    Ok(_) => done.updated += 1,
                    // includes "somebody else saved this product meanwhile" (`SaveError::Conflict`)
                    Err(e) => done.failed.push((product.meta.id.clone(), e.to_string())),
                }
            }
            _ => {}
        }
    }
    done
}
