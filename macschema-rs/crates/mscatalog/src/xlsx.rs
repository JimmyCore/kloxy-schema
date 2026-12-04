//! Reads the cell values of an Excel workbook (`.xlsx`, `.xlsm`): every sheet as rows of text.
//!
//! Only what a product list needs: text, numbers and booleans as Excel shows them unformatted
//! (no formulas are computed, the stored result is taken; no styles, no dates as dates).
//! An `.xlsx` is a ZIP archive of XML files; both are read here without a further library
//! (`miniz_oxide` inflates, `roxmltree` parses).

use std::collections::BTreeMap;

/// Largest unpacked part that is read (a sheet with 100 000 rows stays far below).
const MAX_PART: usize = 50 * 1024 * 1024;

/// Most rows of a sheet (Excel itself allows 1 048 576; a product list stays far below). A file with more is refused,
/// not cut, so a price list never loses its end unnoticed.
pub const MAX_ROWS: usize = 200_000;

/// Most columns of a sheet (Excel's own limit, column XFD).
const MAX_COLS: usize = 16_384;

/// One sheet: its name and the rows (cells trimmed, short rows are not padded).
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

/// Entries of a ZIP archive by name → (method, compressed bytes).
struct Zip<'a> {
    entries: BTreeMap<String, (u16, &'a [u8])>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

impl<'a> Zip<'a> {
    fn open(b: &'a [u8]) -> Result<Zip<'a>, String> {
        const NOT: &str = "keine Excel-Datei (.xlsx)";
        // end of central directory: at the end, before a comment of at most 64 KB
        let lo = b.len().saturating_sub(22 + 65_535);
        let eocd = (lo..b.len().saturating_sub(21)).rev().find(|&i| u32_at(b, i) == Some(0x0605_4b50)).ok_or(NOT)?;
        let count = u16_at(b, eocd + 10).ok_or(NOT)? as usize;
        let mut at = u32_at(b, eocd + 16).ok_or(NOT)? as usize;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            if u32_at(b, at) != Some(0x0201_4b50) {
                return Err(NOT.into());
            }
            let method = u16_at(b, at + 10).ok_or(NOT)?;
            let size = u32_at(b, at + 20).ok_or(NOT)? as usize;
            let (n, e, c) = (u16_at(b, at + 28).ok_or(NOT)? as usize, u16_at(b, at + 30).ok_or(NOT)? as usize, u16_at(b, at + 32).ok_or(NOT)? as usize);
            let local = u32_at(b, at + 42).ok_or(NOT)? as usize;
            let name = String::from_utf8_lossy(b.get(at + 46..at + 46 + n).ok_or(NOT)?).replace('\\', "/");
            at += 46 + n + e + c;
            // the local header repeats name and extra field with its own lengths
            if u32_at(b, local) != Some(0x0403_4b50) {
                return Err(NOT.into());
            }
            let start = local + 30 + u16_at(b, local + 26).ok_or(NOT)? as usize + u16_at(b, local + 28).ok_or(NOT)? as usize;
            let data = b.get(start..start + size).ok_or("Excel-Datei ist abgeschnitten")?;
            entries.insert(name, (method, data));
        }
        Ok(Zip { entries })
    }

    /// Unpacked part, `None` when it does not exist.
    fn part(&self, name: &str) -> Result<Option<String>, String> {
        let Some((method, data)) = self.entries.get(name.trim_start_matches('/')) else { return Ok(None) };
        let bytes = match method {
            0 if data.len() > MAX_PART => return Err(format!("{name} ist zu gross (höchstens {} MB je Teil)", MAX_PART / 1048576)),
            0 => data.to_vec(),
            8 => {
                miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_PART).map_err(|_| format!("{name} lässt sich nicht entpacken oder ist entpackt grösser als {} MB", MAX_PART / 1048576))?
            }
            m => return Err(format!("{name}: Packverfahren {m} wird nicht unterstützt")),
        };
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }
}

fn parse_xml<'i>(name: &str, text: &'i str) -> Result<roxmltree::Document<'i>, String> {
    roxmltree::Document::parse(text).map_err(|e| format!("{name}: {e}"))
}

/// Text of a string item (`<si>` or `<is>`): all `<t>`, phonetic hints (`<rPh>`) left out.
fn item_text(n: roxmltree::Node) -> String {
    n.descendants().filter(|d| d.tag_name().name() == "t" && !d.ancestors().any(|a| a.tag_name().name() == "rPh")).filter_map(|d| d.text()).collect()
}

/// `"BC12"` → column index 54 (A = 0).
fn column_of(r: &str) -> Option<usize> {
    let letters: String = r.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    if letters.is_empty() {
        return None;
    }
    Some(letters.chars().fold(0usize, |acc, c| acc * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)) - 1)
}

/// `1250` stays `1250`, `12.5` stays `12.5`; binary noise like `0.30000000000000004` is rounded away.
fn number_text(v: &str) -> String {
    match v.trim().parse::<f64>() {
        Ok(f) if f.is_finite() => {
            let r = (f * 1e9).round() / 1e9;
            if r == r.trunc() && r.abs() < 1e15 {
                format!("{}", r as i64)
            } else {
                format!("{r}")
            }
        }
        _ => v.trim().to_string(),
    }
}

/// Folder of a part (`xl/workbook.xml` → `xl/`) joined with a relative target.
fn resolve(base: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut parts: Vec<&str> = base.rsplit_once('/').map(|(d, _)| d.split('/').collect()).unwrap_or_default();
    for seg in target.split('/') {
        match seg {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// All sheets of a workbook in their order.
pub fn read(bytes: &[u8]) -> Result<Vec<Sheet>, String> {
    let zip = Zip::open(bytes)?;
    // the workbook part is named in the package relations (normally xl/workbook.xml)
    let mut book = "xl/workbook.xml".to_string();
    if let Some(rels) = zip.part("_rels/.rels")? {
        let doc = parse_xml("_rels/.rels", &rels)?;
        if let Some(t) = doc.descendants().find(|n| n.tag_name().name() == "Relationship" && n.attribute("Type").is_some_and(|t| t.ends_with("/officeDocument"))).and_then(|n| n.attribute("Target")) {
            book = resolve("", t);
        }
    }
    let wb = zip.part(&book)?.ok_or("keine Excel-Arbeitsmappe (.xlsx)")?;
    let wb = parse_xml(&book, &wb)?;
    let rels_name = match book.rsplit_once('/') {
        Some((d, f)) => format!("{d}/_rels/{f}.rels"),
        None => format!("_rels/{book}.rels"),
    };
    let mut targets: BTreeMap<String, String> = BTreeMap::new();
    let mut shared_name = None;
    if let Some(rels) = zip.part(&rels_name)? {
        let doc = parse_xml(&rels_name, &rels)?;
        for r in doc.descendants().filter(|n| n.tag_name().name() == "Relationship") {
            let (Some(id), Some(t)) = (r.attribute("Id"), r.attribute("Target")) else { continue };
            if r.attribute("Type").is_some_and(|t| t.ends_with("/sharedStrings")) {
                shared_name = Some(resolve(&book, t));
            }
            targets.insert(id.to_string(), resolve(&book, t));
        }
    }
    let shared: Vec<String> = match zip.part(shared_name.as_deref().unwrap_or("xl/sharedStrings.xml"))? {
        Some(s) => {
            let doc = parse_xml("sharedStrings.xml", &s)?;
            doc.root_element().children().filter(|n| n.tag_name().name() == "si").map(item_text).collect()
        }
        None => Vec::new(),
    };

    let mut out = Vec::new();
    for s in wb.descendants().filter(|n| n.tag_name().name() == "sheet") {
        let name = s.attribute("name").unwrap_or("Tabelle").to_string();
        // r:id lives in the relationships namespace; take any attribute named "id" that is not the plain sheetId
        let rid = s.attributes().find(|a| a.name() == "id" && a.namespace().is_some()).map(|a| a.value().to_string());
        let Some(path) = rid.and_then(|r| targets.get(&r).cloned()) else { continue };
        // chart sheets and the like have no sheetData
        let Some(text) = zip.part(&path)? else { continue };
        let doc = parse_xml(&path, &text)?;
        let mut rows: Vec<Vec<String>> = Vec::new();
        for row in doc.descendants().filter(|n| n.tag_name().name() == "row") {
            // rows may skip numbers (empty rows are not stored); keep the gaps so row numbers match Excel
            if let Some(r) = row.attribute("r").and_then(|r| r.parse::<usize>().ok()) {
                if r > MAX_ROWS {
                    return Err(format!("Blatt „{name}“ hat mehr als {MAX_ROWS} Zeilen: die Liste in Excel kürzen oder als CSV in Teilen einlesen"));
                }
                while rows.len() + 1 < r {
                    rows.push(Vec::new());
                }
            }
            let mut cells: Vec<String> = Vec::new();
            for c in row.children().filter(|n| n.tag_name().name() == "c") {
                let col = c.attribute("r").and_then(column_of).unwrap_or(cells.len());
                if col >= MAX_COLS {
                    continue;
                }
                let v = c.children().find(|n| n.tag_name().name() == "v").and_then(|n| n.text()).unwrap_or("");
                let value = match c.attribute("t") {
                    Some("s") => v.trim().parse::<usize>().ok().and_then(|i| shared.get(i).cloned()).unwrap_or_default(),
                    Some("inlineStr") => c.children().find(|n| n.tag_name().name() == "is").map(item_text).unwrap_or_default(),
                    Some("str") => v.to_string(),
                    Some("b") => {
                        if v.trim() == "1" {
                            "WAHR".into()
                        } else {
                            "FALSCH".into()
                        }
                    }
                    Some("e") => String::new(),
                    _ if v.is_empty() => String::new(),
                    _ => number_text(v),
                };
                if col >= cells.len() {
                    cells.resize(col + 1, String::new());
                }
                cells[col] = value.trim().to_string();
            }
            while cells.last().is_some_and(|c| c.is_empty()) {
                cells.pop();
            }
            rows.push(cells);
            if rows.len() > MAX_ROWS {
                return Err(format!("Blatt „{name}“ hat mehr als {MAX_ROWS} Zeilen: die Liste in Excel kürzen oder als CSV in Teilen einlesen"));
            }
        }
        out.push(Sheet { name, rows });
    }
    if out.is_empty() {
        return Err("die Arbeitsmappe enthält keine Tabellenblätter".into());
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod testzip {
    //! Builds small `.xlsx` files for tests (stored, not packed).

    fn crc32(b: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &x in b {
            c ^= x as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
        }
        !c
    }

    pub fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let (mut out, mut central) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let (n, d) = (name.as_bytes(), data.as_bytes());
            let off = out.len() as u32;
            let crc = crc32(d);
            let head = |sig: u32, central: bool| {
                let mut h = sig.to_le_bytes().to_vec();
                if central {
                    h.extend(20u16.to_le_bytes());
                }
                h.extend(20u16.to_le_bytes());
                h.extend(0u16.to_le_bytes()); // flags
                h.extend(0u16.to_le_bytes()); // stored
                h.extend(0u32.to_le_bytes()); // time, date
                h.extend(crc.to_le_bytes());
                h.extend((d.len() as u32).to_le_bytes());
                h.extend((d.len() as u32).to_le_bytes());
                h.extend((n.len() as u16).to_le_bytes());
                h.extend(0u16.to_le_bytes());
                if central {
                    h.extend([0u8; 6]); // comment len, disk, internal attr
                    h.extend(0u32.to_le_bytes()); // external attr
                    h.extend(off.to_le_bytes());
                }
                h.extend(n);
                h
            };
            out.extend(head(0x0403_4b50, false));
            out.extend(d);
            central.extend(head(0x0201_4b50, true));
        }
        let at = out.len() as u32;
        out.extend(&central);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((central.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }

    /// A workbook with one sheet "Preise" whose cells are given as XML of `<sheetData>`.
    pub fn workbook(sheet_data: &str, shared: &[&str]) -> Vec<u8> {
        let ns = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
        let book = format!(r#"<?xml version="1.0" encoding="UTF-8"?><workbook {ns}><sheets><sheet name="Preise" sheetId="1" r:id="rId1"/></sheets></workbook>"#);
        let rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/></Relationships>"#;
        let sst = format!(r#"<?xml version="1.0"?><sst {ns}>{}</sst>"#, shared.iter().map(|s| format!("<si><t>{s}</t></si>")).collect::<String>());
        let sheet = format!(r#"<?xml version="1.0"?><worksheet {ns}><sheetData>{sheet_data}</sheetData></worksheet>"#);
        let root = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
        zip(&[("_rels/.rels", root), ("xl/workbook.xml", &book), ("xl/_rels/workbook.xml.rels", rels), ("xl/sharedStrings.xml", &sst), ("xl/worksheets/sheet1.xml", &sheet)])
    }
}
