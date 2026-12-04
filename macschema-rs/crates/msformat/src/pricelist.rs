//! Company article list (`schemagpt-preise.csv`): price, supplier, ETIM class,
//! name and maker per article type.
//!
//! The file is a plain CSV (`;`, UTF-8 with BOM, opens in Excel). It
//! supplements EWF's article data and overrides them where a cell is
//! filled in; EWF's files are never touched.
//! Columns are found by their names, so the file of an older version
//! (`Typ;Preis;Lieferant;ETIM`) and foreign price lists read the same way.

use crate::session::cabinet::{parse_price, PriceEntry};
use std::collections::HashMap;

pub const HEADER: &str = "Typ;Preis;Lieferant;ETIM;Bezeichnung;Hersteller;Bemerkung";

/// One article of the company list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub typ: String,
    /// as typed; see [`Row::price_value`]
    pub price: String,
    pub supplier: String,
    pub etim: String,
    pub name: String,
    pub maker: String,
    pub note: String,
}

impl Row {
    pub fn price_value(&self) -> Option<f64> {
        parse_price(&self.price)
    }

    pub fn to_entry(&self) -> PriceEntry {
        PriceEntry {
            price: self.price_value(),
            supplier: self.supplier.trim().to_string(),
            etim: self.etim.trim().to_string(),
            name: self.name.trim().to_string(),
            maker: self.maker.trim().to_string(),
        }
    }

    /// Fills the empty cells from another row (never replaces something).
    pub fn fill_from(&mut self, o: &Row) {
        for (a, b) in [(&mut self.price, &o.price), (&mut self.supplier, &o.supplier), (&mut self.etim, &o.etim), (&mut self.name, &o.name), (&mut self.maker, &o.maker), (&mut self.note, &o.note)] {
            if a.trim().is_empty() && !b.trim().is_empty() {
                *a = b.clone();
            }
        }
    }
}

/// Problem with an ETIM class, `None` if it is fine or empty.
/// ETIM classes are written `EC` and six digits (`EC000042`).
pub fn check_etim(s: &str) -> Option<&'static str> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let ok = t.len() == 8 && t.starts_with("EC") && t[2..].bytes().all(|b| b.is_ascii_digit());
    if ok {
        None
    } else {
        Some("ETIM-Klasse: „EC“ und sechs Ziffern, z. B. EC000042")
    }
}

/// Brings an ETIM class into the usual form (`ec42` stays as it is, `EC 000042` → `EC000042`, `42` → `EC000042`).
pub fn tidy_etim(s: &str) -> String {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let up = t.to_uppercase();
    let digits = up.strip_prefix("EC").unwrap_or(&up);
    if !digits.is_empty() && digits.len() <= 6 && digits.bytes().all(|b| b.is_ascii_digit()) {
        return format!("EC{digits:0>6}");
    }
    t
}

/// Splits one line at `delim`, honours `"…"` with doubled quotes.
fn split_line(l: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut it = l.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            c if c == delim && !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            c => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

/// Text of a file: UTF-8, else Windows-Latin (Excel in Western Europe); without BOM.
pub fn decode(bytes: &[u8]) -> String {
    let text = match String::from_utf8(bytes.to_vec()) {
        Ok(t) => t,
        Err(_) => bytes.iter().map(|b| *b as char).collect(),
    };
    text.trim_start_matches('\u{feff}').to_string()
}

/// Reads rows from CSV / tab text; columns by name. `Err` if there is no type column.
pub fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut lines = text.lines();
    let Some(head) = lines.next() else { return Ok(vec![]) };
    let delim = [';', '\t', ','].into_iter().max_by_key(|d| head.matches(*d).count()).unwrap_or(';');
    let cols: Vec<String> = split_line(head, delim).into_iter().map(|c| c.to_lowercase()).collect();
    let find = |keys: &[&str]| cols.iter().position(|c| keys.iter().any(|k| c.contains(k)));
    let Some(ti) = find(&["typ", "artikel", "bestell", "article"]) else {
        return Err(format!("Keine Spalte „Typ“ / „Artikel“ gefunden. Spalten: {}", cols.join(", ")));
    };
    let pi = find(&["preis", "price", "netto"]);
    let li = find(&["lieferant", "supplier", "händler", "haendler"]);
    let ei = find(&["etim"]);
    let ni = find(&["bezeichnung", "name", "beschreibung"]);
    let mi = find(&["hersteller", "maker", "manufacturer"]);
    let bi = find(&["bemerkung", "note", "kommentar"]);
    let mut out = Vec::new();
    for l in lines {
        if l.trim().is_empty() {
            continue;
        }
        let v: Vec<String> = split_line(l, delim).iter().map(|c| unguard_cell(c)).collect();
        let get = |i: Option<usize>| i.and_then(|i| v.get(i)).cloned().unwrap_or_default();
        let typ = v.get(ti).cloned().unwrap_or_default();
        if typ.is_empty() {
            continue;
        }
        out.push(Row { typ, price: get(pi), supplier: get(li), etim: get(ei), name: get(ni), maker: get(mi), note: get(bi) });
    }
    Ok(out)
}

/// Excel liest Zellen, die mit `=`, `+`, `-` oder `@` (oder Tabulator / Zeilenanfang CR) beginnen (Kennzeichen wie `-K1`,
/// `=H12`), als Formel. Ein Apostroph davor macht sie zu Text. Reine Zahlen (`-5.00`) bleiben, wie sie sind.
pub fn guard_cell(s: &str) -> String {
    // eine schlichte Zahl (`-5.00`, `+12,5`) ist harmlos; `+3E2` ist ein Ort, kein Zahlenwert
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    let (int, frac) = body.split_once(['.', ',']).unwrap_or((body, "0"));
    let is_number = !int.is_empty() && int.bytes().all(|b| b.is_ascii_digit()) && !frac.is_empty() && frac.bytes().all(|b| b.is_ascii_digit());
    // ein Wert, der selbst mit `'` und einem Formelanfang beginnt, bekommt ebenfalls einen Apostroph (sonst verlöre ihn `unguard_cell`)
    let quoted = s.strip_prefix('\'').map(|r| r.starts_with(['=', '+', '-', '@', '\t', '\r'])).unwrap_or(false);
    if (s.starts_with(['=', '+', '-', '@', '\t', '\r']) && !is_number) || quoted {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

/// Das Gegenstück zu [`guard_cell`] beim Einlesen: der Apostroph vor `=`, `+`, `-`, `@`, Tabulator oder CR fällt weg.
pub fn unguard_cell(s: &str) -> String {
    let mut c = s.chars();
    let formula = |ch: Option<char>| matches!(ch, Some('=' | '+' | '-' | '@' | '\t' | '\r'));
    if c.next() == Some('\'') && (formula(c.next()) || (s[1..].starts_with('\'') && formula(s[2..].chars().next()))) {
        s[1..].to_string()
    } else {
        s.to_string()
    }
}

/// Eine Zelle für eine CSV-Ausgabe mit Semikolon: Zeilenumbrüche werden zu Leerzeichen, Formelanfänge geschützt
/// ([`guard_cell`]), Zellen mit `;` oder `"` in Anführungszeichen. Die zentrale Stelle für jeden CSV-Export mit Nutzertext.
pub fn csv_field(s: &str) -> String {
    let s = guard_cell(&s.replace(['\n', '\r'], " "));
    if s.contains(';') || s.contains('"') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn cell(s: &str) -> String {
    csv_field(s)
}

/// CSV text of the rows (BOM, `;`, CRLF). Prices that can be read are written with two decimals.
pub fn to_csv(rows: &[Row]) -> String {
    let mut out = String::from("\u{feff}");
    out.push_str(HEADER);
    out.push_str("\r\n");
    for r in rows.iter().filter(|r| !r.typ.trim().is_empty()) {
        let price = r.price_value().map(|p| format!("{p:.2}")).unwrap_or_else(|| cell(r.price.trim()));
        out.push_str(&[cell(r.typ.trim()), price, cell(r.supplier.trim()), cell(r.etim.trim()), cell(r.name.trim()), cell(r.maker.trim()), cell(r.note.trim())].join(";"));
        out.push_str("\r\n");
    }
    out
}

/// Entries by type for the parts list.
pub fn to_map(rows: &[Row]) -> HashMap<String, PriceEntry> {
    rows.iter().filter(|r| !r.typ.trim().is_empty()).map(|r| (r.typ.trim().to_string(), r.to_entry())).collect()
}

/// Result of [`merge`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MergeCount {
    pub added: usize,
    pub updated: usize,
}

/// Takes the rows of `new` into `rows`: new types are added, known types get
/// the filled-in cells of the new row; empty cells never delete anything.
pub fn merge(rows: &mut Vec<Row>, new: Vec<Row>) -> MergeCount {
    let mut n = MergeCount::default();
    for r in new {
        match rows.iter_mut().find(|x| x.typ.trim() == r.typ.trim()) {
            Some(x) => {
                let before = x.clone();
                for (a, b) in [(&mut x.price, &r.price), (&mut x.supplier, &r.supplier), (&mut x.etim, &r.etim), (&mut x.name, &r.name), (&mut x.maker, &r.maker), (&mut x.note, &r.note)] {
                    if !b.trim().is_empty() {
                        *a = b.clone();
                    }
                }
                if *x != before {
                    n.updated += 1;
                }
            }
            None => {
                rows.push(r);
                n.added += 1;
            }
        }
    }
    n
}

/// Checks of the whole list: (row, text) of every problem.
pub fn problems(rows: &[Row]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        if r.typ.trim().is_empty() {
            continue;
        }
        if rows[..i].iter().any(|x| x.typ.trim() == r.typ.trim()) {
            out.push((i, format!("{}: Typ steht mehrfach in der Liste", r.typ.trim())));
        }
        if !r.price.trim().is_empty() && r.price_value().is_none() {
            out.push((i, format!("{}: Preis „{}“ nicht lesbar", r.typ.trim(), r.price.trim())));
        }
        if r.price_value().map(|p| p < 0.0).unwrap_or(false) {
            out.push((i, format!("{}: negativer Preis", r.typ.trim())));
        }
        if let Some(m) = check_etim(&r.etim) {
            out.push((i, format!("{}: {m}", r.typ.trim())));
        }
    }
    out
}

#[cfg(test)]
mod guard_roundtrip {
    use super::{guard_cell, unguard_cell};

    #[test]
    fn values_with_leading_apostrophe_survive() {
        for v in ["=K1", "-K1", "+3E2", "@x", "'=K1", "'-5", "-5.00", "normal", "'normal", ""] {
            assert_eq!(unguard_cell(&guard_cell(v)), v, "{v}");
        }
    }
}
