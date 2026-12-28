//! Reads the cell values of an Excel workbook (`.xlsx`, `.xlsm`): every sheet as rows of text.
//!
//! Only what a product list needs: text, numbers and booleans as Excel shows them unformatted
//! (no formulas are computed, the stored result is taken; no styles, no dates as dates).
//! An `.xlsx` is a ZIP archive of XML files; both are read here without a further library
//! (`miniz_oxide` inflates, `roxmltree` parses).

use crate::zip::Archive;
use std::collections::BTreeMap;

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

fn parse_xml<'i>(name: &str, text: &'i str) -> Result<roxmltree::Document<'i>, String> {
    roxmltree::Document::parse(text).map_err(|e| format!("{name}: {e}"))
}

/// Text of a string item (`<si>` or `<is>`): all `<t>`, phonetic hints (`<rPh>`) left out.
fn item_text(n: roxmltree::Node) -> String {
    n.descendants().filter(|d| d.tag_name().name() == "t" && !d.ancestors().any(|a| a.tag_name().name() == "rPh")).filter_map(|d| d.text()).collect()
}

/// `"BC12"` → column index 54 (A = 0).
fn column_of(r: &str) -> Option<usize> {
    let mut col = 0;
    for letter in r.bytes().take_while(u8::is_ascii_alphabetic) {
        col = col * 26 + usize::from(letter.to_ascii_uppercase() - b'A' + 1);
        if col > MAX_COLS {
            return Some(MAX_COLS);
        }
    }
    col.checked_sub(1)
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
    let zip = Archive::open(bytes, "keine Excel-Datei (.xlsx)")?;
    // the workbook part is named in the package relations (normally xl/workbook.xml)
    let mut book = "xl/workbook.xml".to_string();
    if let Some(rels) = zip.text("_rels/.rels")? {
        let doc = parse_xml("_rels/.rels", &rels)?;
        if let Some(t) = doc.descendants().find(|n| n.tag_name().name() == "Relationship" && n.attribute("Type").is_some_and(|t| t.ends_with("/officeDocument"))).and_then(|n| n.attribute("Target")) {
            book = resolve("", t);
        }
    }
    let wb = zip.text(&book)?.ok_or("keine Excel-Arbeitsmappe (.xlsx)")?;
    let wb = parse_xml(&book, &wb)?;
    let rels_name = match book.rsplit_once('/') {
        Some((d, f)) => format!("{d}/_rels/{f}.rels"),
        None => format!("_rels/{book}.rels"),
    };
    let mut targets: BTreeMap<String, String> = BTreeMap::new();
    let mut shared_name = None;
    if let Some(rels) = zip.text(&rels_name)? {
        let doc = parse_xml(&rels_name, &rels)?;
        for r in doc.descendants().filter(|n| n.tag_name().name() == "Relationship") {
            let (Some(id), Some(t)) = (r.attribute("Id"), r.attribute("Target")) else { continue };
            if r.attribute("Type").is_some_and(|t| t.ends_with("/sharedStrings")) {
                shared_name = Some(resolve(&book, t));
            }
            targets.insert(id.to_string(), resolve(&book, t));
        }
    }
    let shared: Vec<String> = match zip.text(shared_name.as_deref().unwrap_or("xl/sharedStrings.xml"))? {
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
        let Some(text) = zip.text(&path)? else { continue };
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

#[cfg(test)]
mod tests {
    use super::testzip;
    use crate::import::{guess_header, read_sheets, Table};

    #[test]
    fn out_of_range_columns_do_not_shift_values_or_overflow() {
        let data = r#"<row><c r="AAAAAAAAAAAAAAAAAAAA1"><v>1</v></c><c r="B1"><v>2</v></c></row>"#;
        assert_eq!(read_sheets("x.xlsx", &testzip::workbook(data, &[])).unwrap()[0].rows[0], ["", "2"]);
    }

    #[test]
    fn an_excel_workbook_is_read_with_shared_and_inline_strings_numbers_and_gaps() {
        // row 1 title, row 2 empty (not stored), row 3 header, row 4 data with a skipped column C
        let data = r#"<row r="1"><c r="A1" t="s"><v>0</v></c></row>
<row r="3"><c r="A3" t="s"><v>1</v></c><c r="B3" t="s"><v>2</v></c><c r="D3" t="inlineStr"><is><t>Preis</t></is></c></row>
<row r="4"><c r="A4" t="s"><v>3</v></c><c r="B4" t="str"><v>Magna3 32-80</v></c><c r="D4"><v>1250.5000000000002</v></c><c r="E4" t="b"><v>1</v></c><c r="F4"><v>4</v></c></row>"#;
        let bytes = testzip::workbook(data, &["Preisliste 2026", "Hersteller", "Typ", "Grundfos &amp; Co"]);
        let sheets = read_sheets("liste.xlsx", &bytes).unwrap();
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].name, "Preise");
        let r = &sheets[0].rows;
        assert_eq!(r.len(), 4);
        assert_eq!(r[0], vec!["Preisliste 2026"]);
        assert!(r[1].is_empty());
        assert_eq!(r[2], vec!["Hersteller", "Typ", "", "Preis"]);
        assert_eq!(r[3], vec!["Grundfos & Co", "Magna3 32-80", "", "1250.5", "WAHR", "4"]);
        // the header is found below the title line
        assert_eq!(guess_header(r), 2);
        let t = Table::from_rows(r.clone(), 2);
        assert_eq!((t.headers.len(), t.rows.len(), t.line(0)), (4, 1, 4));
        // too many rows (also a single one far down) and too wide parts are refused, not cut off
        let far = testzip::workbook(r#"<row r="1"><c r="A1"><v>1</v></c></row><row r="300000"><c r="A300000"><v>1</v></c></row>"#, &[]);
        assert!(read_sheets("x.xlsx", &far).unwrap_err().contains("Zeilen"));
        let many: String = (1..=super::MAX_ROWS + 1).map(|i| format!(r#"<row><c><v>{i}</v></c></row>"#)).collect();
        assert!(read_sheets("x.xlsx", &testzip::workbook(&many, &[])).unwrap_err().contains("Zeilen"));
        let wide = testzip::workbook(r#"<row r="1"><c r="A1"><v>1</v></c><c r="XFE1"><v>2</v></c></row>"#, &[]);
        assert_eq!(read_sheets("x.xlsx", &wide).unwrap()[0].rows[0], vec!["1"]);
        // not a workbook, old format
        assert!(read_sheets("x.xlsx", b"nonsense").is_err());
        assert!(read_sheets("x.xls", b"").unwrap_err().contains(".xlsx"));
        // CSV: one sheet named after the file, all rows kept for the header choice
        let csv = read_sheets(
            "Preise Wilo.csv",
            "Liste

Hersteller;Typ
Wilo;Stratos
"
            .as_bytes(),
        )
        .unwrap();
        assert_eq!((csv[0].name.as_str(), csv[0].rows.len(), guess_header(&csv[0].rows)), ("Preise Wilo", 4, 2));
    }
}
