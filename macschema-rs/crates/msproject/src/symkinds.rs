//! Arten der Symbole für den Symbol-Editor (Plan `docs/symbolbibliothek-plan.md` 4.2, B9): je Art die Objektart im
//! Format, der Kennbuchstabe, die Pflichtfelder und wie viele Anschlüsse sie hat. Dazu je Art eine Vorlage
//! ([`template`]) mit Rahmen, Anschlüssen und Feldern an den Stellen, die Werkzeuge, Kontaktspiegel und Listen
//! erwarten; der Zeichner ändert nur noch die Grafik.

use msformat::symwrite::SymbolSpec;

/// Eine Art. `kind` enthält `*` an der Stelle des Kennbuchstabens (`MGer_*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindDef {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: &'static str,
    /// Kennbuchstabe ohne Wahl, bei freier Wahl die Vorgabe
    pub letter: &'static str,
    /// Felder, die das Symbol haben muss
    pub fields: &'static [&'static str],
    /// kleinste und grösste Zahl der Anschlüsse (`None`: beliebig viele)
    pub pins: (usize, Option<usize>),
}

impl KindDef {
    /// Der Kennbuchstabe ist frei wählbar.
    pub fn letter_free(&self) -> bool {
        self.kind.contains('*')
    }

    /// Objektart mit dem Kennbuchstaben (`MGer_B`); bei fester Art der Wert der Tabelle.
    pub fn kind_with(&self, letter: &str) -> String {
        let l = letter.trim().to_uppercase();
        let l = if l.len() == 1 && l.chars().all(|c| c.is_ascii_uppercase()) { l } else { self.letter.to_string() };
        self.kind.replace('*', &l)
    }
}

const fn def(key: &'static str, label: &'static str, kind: &'static str, letter: &'static str, fields: &'static [&'static str], pins: (usize, Option<usize>)) -> KindDef {
    KindDef { key, label, kind, letter, fields, pins }
}

/// Die Arten, in der Reihenfolge des Menüs «Neu».
pub const KINDS: &[KindDef] = &[
    def("geraet", "Gerät", "MGer_*", "B", &["sKen"], (0, None)),
    def("hauptelement", "Spule, Hauptelement mit Kontaktspiegel", "MKon_*", "K", &["sKen"], (1, None)),
    def("schliesser", "Kontakt Schliesser", "LKon_NC", "", &["sKen", "sLge"], (2, Some(2))),
    def("oeffner", "Kontakt Öffner", "LKon_NO", "", &["sKen", "sLge"], (2, Some(2))),
    def("umschalter", "Kontakt Umschalter", "LKon_NS", "", &["sKen", "sLge"], (3, Some(3))),
    def("hauptkontakt", "Hauptkontakt dreipolig", "LKon_3L", "", &["sKen", "sLge"], (6, Some(6))),
    def("klemme.erste", "Klemme, erste der Leiste", "MKle_X", "X", &["sKen"], (1, Some(2))),
    def("klemme.folgende", "Klemme, folgende", "mKle_X", "X", &[], (1, Some(2))),
    def("kabel", "Kabel", "MKab_W", "W", &["sKen"], (1, None)),
    def("ader", "Ader", "mKab_W", "W", &[], (1, None)),
    def("verweis.vor", "Verweis auf das nächste Blatt", "lAbb_nxt", "", &["sLge"], (1, Some(1))),
    def("verweis.zurueck", "Verweis auf das vorige Blatt", "lAbb_prv", "", &["sLge"], (1, Some(1))),
    def("sps", "SPS-Kasten", "lMod_000", "", &[], (0, None)),
    def("grafik", "Grafik ohne Gerät", "", "", &[], (0, Some(0))),
];

/// Die Art einer Objektart und der Kennbuchstabe (`MGer_M` → Gerät, `M`). Unbekannte Arten: `None`.
pub fn of(kind: &str) -> Option<(&'static KindDef, String)> {
    let k = kind.trim();
    if let Some(d) = KINDS.iter().find(|d| !d.letter_free() && d.kind == k) {
        return Some((d, d.letter.to_string()));
    }
    KINDS.iter().filter(|d| d.letter_free()).find_map(|d| {
        let pre = d.kind.trim_end_matches('*');
        let l = k.strip_prefix(pre)?;
        (l.len() == 1 && l.chars().all(|c| c.is_ascii_uppercase())).then(|| (d, l.to_string()))
    })
}

pub fn def_of(key: &str) -> Option<&'static KindDef> {
    KINDS.iter().find(|d| d.key == key)
}

/// Vorlage einer Art: Zeichnung als Ausgangspunkt, Anschlüsse, Felder und Rahmen; ohne Kennung und Namen.
pub fn template(key: &str, letter: &str) -> Option<SymbolSpec> {
    let d = def_of(key)?;
    let mut s = crate::elektrosymbols::vorlage(key)?;
    s.id.clear();
    s.name.clear();
    s.typ.clear();
    s.kind = d.kind_with(letter);
    Some(s)
}

/// Feld einer Art in Worten (`sKen` → Kennzeichen).
pub fn field_label(kind: &str) -> &'static str {
    match kind {
        "sKen" => "Kennzeichen",
        "sTyp" => "Typ",
        "sBez" => "Bezeichnung",
        "sOrt" => "Ort",
        "sLge" => "Lage / Verweis",
        "sTx1" => "Text 1",
        "sTx2" => "Text 2",
        "sTx3" => "Text 3",
        "sTx4" => "Text 4",
        "sBem" => "Bemerkung",
        _ => "Text",
    }
}

/// Felder, die der Editor anbietet.
pub const FIELD_KINDS: &[&str] = &["sKen", "sTyp", "sBez", "sOrt", "sLge", "sTx1", "sTx2", "sTx3", "sTx4", "sBem"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_template_that_meets_its_own_rules() {
        for d in KINDS {
            let s = template(d.key, "").unwrap_or_else(|| panic!("Vorlage fehlt: {}", d.key));
            assert_eq!(of(&s.kind).map(|(x, _)| x.key), if d.kind.is_empty() { Some("grafik") } else { Some(d.key) }, "{}", d.key);
            for f in d.fields {
                assert!(s.fields.iter().any(|x| x.kind == *f), "{}: Feld {f} fehlt", d.key);
            }
            assert!(s.pins.len() >= d.pins.0 && d.pins.1.is_none_or(|m| s.pins.len() <= m), "{}: {} Anschlüsse", d.key, s.pins.len());
            assert!(s.frame[2] > 0.0 && s.frame[3] > 0.0, "{}: Rahmen", d.key);
        }
    }

    #[test]
    fn the_letter_is_read_and_set() {
        assert_eq!(of("MGer_M").map(|(d, l)| (d.key, l)), Some(("geraet", "M".to_string())));
        assert_eq!(of("MKon_Q").map(|(d, l)| (d.key, l)), Some(("hauptelement", "Q".to_string())));
        assert_eq!(of("mKle_X").map(|(d, _)| d.key), Some("klemme.folgende"));
        assert_eq!(of("LKon_NC").map(|(d, _)| d.key), Some("schliesser"));
        assert!(of("MGer_").is_none() && of("Quatsch").is_none());
        let g = def_of("geraet").unwrap();
        assert_eq!(g.kind_with("y"), "MGer_Y");
        assert_eq!(g.kind_with("12"), "MGer_B");
        assert_eq!(template("hauptelement", "S").unwrap().kind, "MKon_S");
        // die Spule bringt den Kontaktspiegel mit
        assert!(!template("hauptelement", "").unwrap().extra.is_empty());
    }
}
