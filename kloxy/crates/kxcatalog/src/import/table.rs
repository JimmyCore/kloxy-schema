//! Reading a list file into rows and cells.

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
