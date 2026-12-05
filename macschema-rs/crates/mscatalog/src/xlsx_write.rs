//! Writes an Excel workbook (`.xlsx`) from rows of text: the counterpart of `xlsx::read` for lists and exports.
//!
//! Only what a list needs: one or more sheets, the first row bold and frozen with a filter, column widths from the
//! text, numbers as numbers (texts like `0100` or `X1:2` stay text). The ZIP is written here (`miniz_oxide` deflates),
//! no further library.

use crate::xlsx::Sheet;

/// CRC-32 (IEEE) of the bytes, as the ZIP format wants it.
fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *t = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for b in data {
        c = table[((c ^ *b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// ZIP archive of the files (deflated).
fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in files {
        let packed = miniz_oxide::deflate::compress_to_vec(data, 6);
        let crc = crc32(data);
        let at = out.len() as u32;
        let head = |sig: u32, central_entry: bool| {
            let mut h: Vec<u8> = Vec::new();
            h.extend_from_slice(&sig.to_le_bytes());
            if central_entry {
                h.extend_from_slice(&20u16.to_le_bytes()); // made by
            }
            h.extend_from_slice(&20u16.to_le_bytes()); // needed
            h.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
            h.extend_from_slice(&8u16.to_le_bytes()); // deflate
            h.extend_from_slice(&0u16.to_le_bytes()); // time
            h.extend_from_slice(&0x21u16.to_le_bytes()); // date 1980-01-01
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            h.extend_from_slice(&(data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes()); // extra
            if central_entry {
                h.extend_from_slice(&0u16.to_le_bytes()); // comment
                h.extend_from_slice(&0u16.to_le_bytes()); // disk
                h.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
                h.extend_from_slice(&0u32.to_le_bytes()); // external attributes
                h.extend_from_slice(&at.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        out.extend(head(0x0403_4b50, false));
        out.extend_from_slice(&packed);
        central.extend(head(0x0201_4b50, true));
    }
    let cd_at = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            // control characters are not allowed in XML 1.0 (tab and line breaks are)
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => o.push(c),
        }
    }
    o
}

/// `0` â†’ `A`, `27` â†’ `AB`.
fn col_name(mut i: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (i % 26) as u8);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

/// A plain number that Excel may show as a number: no leading zeros (`0100` stays text), no `+`, no grouping.
fn as_number(s: &str) -> Option<&str> {
    let t = s.trim();
    if t.is_empty() || t.len() > 15 || t != s {
        return None;
    }
    let digits = t.strip_prefix('-').unwrap_or(t);
    let int = digits.split('.').next().unwrap_or("");
    if int.is_empty() || (int.len() > 1 && int.starts_with('0')) || !digits.chars().all(|c| c.is_ascii_digit() || c == '.') || digits.matches('.').count() > 1 || digits.ends_with('.') {
        return None;
    }
    t.parse::<f64>().ok().filter(|f| f.is_finite()).map(|_| t)
}

fn sheet_xml(rows: &[Vec<String>]) -> String {
    let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut x = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#);
    if rows.len() > 1 {
        x.push_str(r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>"#);
    }
    if ncols > 0 {
        x.push_str("<cols>");
        for c in 0..ncols {
            let len = rows.iter().take(500).filter_map(|r| r.get(c)).map(|s| s.lines().map(|l| l.chars().count()).max().unwrap_or(0)).max().unwrap_or(0);
            let w = (len as f64 * 1.1 + 2.0).clamp(6.0, 60.0);
            x.push_str(&format!(r#"<col min="{n}" max="{n}" width="{w:.1}" customWidth="1"/>"#, n = c + 1));
        }
        x.push_str("</cols>");
    }
    x.push_str("<sheetData>");
    for (ri, r) in rows.iter().enumerate() {
        x.push_str(&format!(r#"<row r="{}">"#, ri + 1));
        for (ci, v) in r.iter().enumerate() {
            if v.is_empty() {
                continue;
            }
            let at = format!("{}{}", col_name(ci), ri + 1);
            let style = if ri == 0 { r#" s="1""# } else { "" };
            match as_number(v).filter(|_| ri > 0) {
                Some(n) => x.push_str(&format!(r#"<c r="{at}"{style}><v>{n}</v></c>"#)),
                None => x.push_str(&format!(r#"<c r="{at}"{style} t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#, esc(v))),
            }
        }
        x.push_str("</row>");
    }
    x.push_str("</sheetData>");
    if rows.len() > 1 && ncols > 0 {
        x.push_str(&format!(r#"<autoFilter ref="A1:{}{}"/>"#, col_name(ncols - 1), rows.len()));
    }
    x.push_str("</worksheet>");
    x
}

/// Excel's rules for sheet names: at most 31 characters, none of `[]:*?/\`, unique.
fn sheet_name(name: &str, taken: &[String]) -> String {
    let clean: String = name.chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect();
    let base = if clean.trim().is_empty() { "Tabelle".to_string() } else { clean.trim().to_string() };
    let mut n = base.clone();
    let mut k = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&n)) {
        let suffix = format!(" ({k})");
        n = format!("{}{suffix}", base.chars().take(31 - suffix.len()).collect::<String>());
        k += 1;
    }
    n
}

/// The workbook as bytes. Each sheet's first row is the header.
pub fn write(sheets: &[Sheet]) -> Vec<u8> {
    let mut names: Vec<String> = Vec::new();
    for s in sheets {
        let n = sheet_name(&s.name, &names);
        names.push(n);
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut ct = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#,
    );
    for i in 0..sheets.len() {
        ct.push_str(&format!(r#"<Override PartName="/xl/worksheets/sheet{}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#, i + 1));
    }
    ct.push_str("</Types>");
    files.push(("[Content_Types].xml".into(), ct.into_bytes()));
    files.push((
        "_rels/.rels".into(),
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_vec(),
    ));
    let mut wb = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>"#,
    );
    let mut rels = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
    for (i, n) in names.iter().enumerate() {
        wb.push_str(&format!(r#"<sheet name="{}" sheetId="{}" r:id="rId{}"/>"#, esc(n), i + 1, i + 1));
        rels.push_str(&format!(r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{}.xml"/>"#, i + 1, i + 1));
    }
    wb.push_str("</sheets></workbook>");
    rels.push_str(&format!(r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#, sheets.len() + 1));
    files.push(("xl/workbook.xml".into(), wb.into_bytes()));
    files.push(("xl/_rels/workbook.xml.rels".into(), rels.into_bytes()));
    files.push((
        "xl/styles.xml".into(),
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs></styleSheet>"#.to_vec(),
    ));
    for (i, s) in sheets.iter().enumerate() {
        files.push((format!("xl/worksheets/sheet{}.xml", i + 1), sheet_xml(&s.rows).into_bytes()));
    }
    zip(&files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_of_a_known_text() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn a_written_workbook_reads_back_the_same() {
        let rows = vec![
            vec!["Leiste".to_string(), "Klemme".into(), "Text".into()],
            vec!["-X1".into(), "2".into(), "Pumpe & Ventil <Nord>".into()],
            vec!["-X1".into(), "10".into(), "Zeile\nzwei".into()],
            vec!["0100".into(), "3.5".into(), String::new()],
        ];
        let bytes = write(&[Sheet { name: "Klemmen: Plan".into(), rows: rows.clone() }, Sheet { name: "Leer".into(), rows: vec![] }]);
        let back = crate::xlsx::read(&bytes).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].name, "Klemmen Plan", "Doppelpunkt ist in Excel-Blattnamen verboten");
        assert_eq!(back[0].rows[0], rows[0]);
        assert_eq!(back[0].rows[1], rows[1]);
        assert_eq!(back[0].rows[2], rows[2]);
        assert_eq!(back[0].rows[3][..2], rows[3][..2], "0100 bleibt Text, 3.5 eine Zahl");
    }

    #[test]
    fn numbers_only_when_they_are_plain() {
        assert_eq!(as_number("12"), Some("12"));
        assert_eq!(as_number("-3.25"), Some("-3.25"));
        for t in ["0100", "1.2.3", "X1", " 5", "1e5", "+4", "5.", ""] {
            assert_eq!(as_number(t), None, "{t}");
        }
    }

    #[test]
    fn sheet_names_follow_excel_rules() {
        let a = sheet_name("Kabel", &[]);
        let b = sheet_name("kabel", std::slice::from_ref(&a));
        assert_eq!((a.as_str(), b.as_str()), ("Kabel", "kabel (2)"));
        assert_eq!(sheet_name(&"x".repeat(40), &[]).chars().count(), 31);
        assert_eq!(col_name(0), "A");
        assert_eq!(col_name(27), "AB");
    }
}
