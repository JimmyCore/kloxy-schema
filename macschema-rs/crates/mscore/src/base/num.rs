//! Zahlen aus Befehlsargumenten und Eingaben: eine gemeinsame Stelle, die nicht-endliche Werte abweist.
//!
//! Rusts `str::parse::<f64>` nimmt auch `nan`, `inf`, `infinity` und `1e999` an. Solche Werte dürfen nie bis ins
//! Dokument kommen (sie würden dort als `NaN`/`inf` stehen und das Blatt unlesbar machen). Alle Befehle lesen ihre
//! Zahlen deshalb über diese Funktionen.

/// Zahl lesen: Leerraum weg, Komma als Dezimalzeichen erlaubt. `None` bei Unsinn und bei nicht-endlichen Werten.
pub fn parse_f64(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let v = if t.contains(',') { t.replace(',', ".").parse::<f64>().ok()? } else { t.parse::<f64>().ok()? };
    v.is_finite().then_some(v)
}

/// Wie [`parse_f64`], aber mit Meldung für die Oberfläche: `was` benennt das Feld („Abstand“, „x“ …).
pub fn parse_f64_for(was: &str, s: &str) -> Result<f64, String> {
    parse_f64(s).ok_or_else(|| format!("{was}: „{}“ ist keine endliche Zahl.", s.trim()))
}

/// Liest der Text wie eine Zahl, ist aber `nan`, `inf` oder zu gross (`1e999`)? Dann ist es eine abzulehnende Eingabe,
/// kein gewöhnlicher Text.
pub fn is_nonfinite_number(s: &str) -> bool {
    let t = s.trim().replace(',', ".");
    matches!(t.parse::<f64>(), Ok(v) if !v.is_finite())
}

/// Alle Werte endlich?
pub fn all_finite(v: &[f64]) -> bool {
    v.iter().all(|x| x.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endliche_zahlen() {
        assert_eq!(parse_f64(" 12,5 "), Some(12.5));
        assert_eq!(parse_f64("-3"), Some(-3.0));
        assert_eq!(parse_f64("1e3"), Some(1000.0));
    }

    #[test]
    fn nicht_endliches_wird_abgewiesen() {
        for s in ["nan", "NaN", "inf", "-inf", "Infinity", "1e999", "-1e999", "", "  ", "abc", "1,2,3"] {
            assert_eq!(parse_f64(s), None, "{s}");
        }
        assert!(parse_f64_for("Abstand", "nan").unwrap_err().contains("Abstand"));
        assert!(is_nonfinite_number("inf") && is_nonfinite_number("NaN") && is_nonfinite_number("1e999"));
        assert!(!is_nonfinite_number("12") && !is_nonfinite_number("abc"));
        assert!(all_finite(&[1.0, 2.0]) && !all_finite(&[1.0, f64::NAN]));
    }
}
