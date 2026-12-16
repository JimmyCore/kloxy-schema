//! Kinds of symbols for the symbol editor: per kind the object kind in the
//! format, the code letter, the required fields and how many pins it has. Plus per kind a template
//! ([`template`]) with frame, pins and fields in the places that tools, contact mirrors and lists
//! expect; the drafter only changes the graphics.

use kxewf::symwrite::SymbolSpec;

/// A kind. `kind` contains `*` in place of the code letter (`MGer_*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindDef {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: &'static str,
    /// code letter without a choice; with a free choice the default
    pub letter: &'static str,
    /// fields the symbol must have
    pub fields: &'static [&'static str],
    /// smallest and largest number of pins (`None`: any number)
    pub pins: (usize, Option<usize>),
}

impl KindDef {
    /// The code letter can be chosen freely.
    pub fn letter_free(&self) -> bool {
        self.kind.contains('*')
    }

    /// Object kind with the code letter (`MGer_B`); for a fixed kind the value of the table.
    pub fn kind_with(&self, letter: &str) -> String {
        let l = letter.trim().to_uppercase();
        let l = if l.len() == 1 && l.chars().all(|c| c.is_ascii_uppercase()) { l } else { self.letter.to_string() };
        self.kind.replace('*', &l)
    }
}

const fn def(key: &'static str, label: &'static str, kind: &'static str, letter: &'static str, fields: &'static [&'static str], pins: (usize, Option<usize>)) -> KindDef {
    KindDef { key, label, kind, letter, fields, pins }
}

/// The kinds, in the order of the menu «Neu».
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

/// The kind of an object kind and the code letter (`MGer_M` → device, `M`). Unknown kinds: `None`.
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

/// Template of a kind: drawing as a starting point, pins, fields and frame; without id and name.
pub fn template(key: &str, letter: &str) -> Option<SymbolSpec> {
    let d = def_of(key)?;
    let def = crate::library::electrical::vorlage(key)?;
    let mut s = kxewf::symwrite::spec_from_file(&kxewf::symdef::symbol_file_of(&def).ok()?);
    s.id.clear();
    s.name.clear();
    s.typ.clear();
    s.kind = d.kind_with(letter);
    Some(s)
}

/// Field of a kind in words (`sKen` → Kennzeichen).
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

/// Fields the editor offers.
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
