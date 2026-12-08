//! Helpers for article data in tables: ETIM classes and CSV cells that Excel must not read as formulas.
//!
//! The company's article master is the catalog (`kxcatalog`); its import reads every table (one reader for CSV, Excel
//! and BMEcat). The old company list `schemagpt-preise.csv` is taken over into the catalog once (`kxcore::articles`).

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
