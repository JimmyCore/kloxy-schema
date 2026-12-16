//! Kinds of symbols for the symbol editor: per kind its role and family, the code letter, the required fields and
//! how many pins it has. Plus per kind a template ([`template`]) with frame, pins and fields in the places that tools,
//! contact mirrors and lists expect; the drafter only changes the graphics.

use kxmodel::symbol::SymbolDefinition;
use kxmodel::{Family, Field, Role};

/// A kind. `family` contains `*` in place of the code letter (`Ger_*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindDef {
    pub key: &'static str,
    pub label: &'static str,
    pub role: Role,
    pub family: &'static str,
    /// code letter without a choice; with a free choice the default
    pub letter: &'static str,
    /// fields the symbol must have
    pub fields: &'static [Field],
    /// smallest and largest number of pins (`None`: any number)
    pub pins: (usize, Option<usize>),
}

impl KindDef {
    /// The code letter can be chosen freely.
    pub fn letter_free(&self) -> bool {
        self.family.contains('*')
    }

    /// Family with the code letter (`Ger_B`); for a fixed kind the value of the table.
    pub fn family_with(&self, letter: &str) -> Family {
        let l = letter.trim().to_uppercase();
        let l = if l.len() == 1 && l.chars().all(|c| c.is_ascii_uppercase()) { l } else { self.letter.to_string() };
        Family::new(self.family.replace('*', &l))
    }
}

const fn def(key: &'static str, label: &'static str, role: Role, family: &'static str, letter: &'static str, fields: &'static [Field], pins: (usize, Option<usize>)) -> KindDef {
    KindDef { key, label, role, family, letter, fields, pins }
}

const TAG: &[Field] = &[Field::Tag];
const TAG_LOCATION: &[Field] = &[Field::Tag, Field::Location];

/// The kinds, in the order of the menu «Neu».
pub const KINDS: &[KindDef] = &[
    def("geraet", "Gerät", Role::Main, "Ger_*", "B", TAG, (0, None)),
    def("hauptelement", "Spule, Hauptelement mit Kontaktspiegel", Role::Main, "Kon_*", "K", TAG, (1, None)),
    def("schliesser", "Kontakt Schliesser", Role::Linked, "Kon_NC", "", TAG_LOCATION, (2, Some(2))),
    def("oeffner", "Kontakt Öffner", Role::Linked, "Kon_NO", "", TAG_LOCATION, (2, Some(2))),
    def("umschalter", "Kontakt Umschalter", Role::Linked, "Kon_NS", "", TAG_LOCATION, (3, Some(3))),
    def("hauptkontakt", "Hauptkontakt dreipolig", Role::Linked, "Kon_3L", "", TAG_LOCATION, (6, Some(6))),
    def("klemme.erste", "Klemme, erste der Leiste", Role::Main, "Kle_X", "X", TAG, (1, Some(2))),
    def("klemme.folgende", "Klemme, folgende", Role::Part, "Kle_X", "X", &[], (1, Some(2))),
    def("kabel", "Kabel", Role::Main, "Kab_W", "W", TAG, (1, None)),
    def("ader", "Ader", Role::Part, "Kab_W", "W", &[], (1, None)),
    def("verweis.vor", "Verweis auf das nächste Blatt", Role::LinkedPart, "Abb_nxt", "", &[Field::Location], (1, Some(1))),
    def("verweis.zurueck", "Verweis auf das vorige Blatt", Role::LinkedPart, "Abb_prv", "", &[Field::Location], (1, Some(1))),
    def("sps", "SPS-Kasten", Role::LinkedPart, "Mod_000", "", &[], (0, None)),
    def("grafik", "Grafik ohne Gerät", Role::Other, "", "", &[], (0, Some(0))),
];

/// The kind of a role and family and the code letter (main symbol of family `Ger_M` → device, `M`). Unknown: `None`.
pub fn of(role: Role, family: &Family) -> Option<(&'static KindDef, String)> {
    let f = family.as_str().trim();
    if let Some(d) = KINDS.iter().find(|d| !d.letter_free() && d.role == role && d.family == f) {
        return Some((d, d.letter.to_string()));
    }
    KINDS.iter().filter(|d| d.letter_free() && d.role == role).find_map(|d| {
        let pre = d.family.trim_end_matches('*');
        let l = f.strip_prefix(pre)?;
        (l.len() == 1 && l.chars().all(|c| c.is_ascii_uppercase())).then(|| (d, l.to_string()))
    })
}

pub fn def_of(key: &str) -> Option<&'static KindDef> {
    KINDS.iter().find(|d| d.key == key)
}

/// Template of a kind: drawing as a starting point, pins, fields and frame; without id, name and article group.
pub fn template(key: &str, letter: &str) -> Option<SymbolDefinition> {
    let d = def_of(key)?;
    let mut def = crate::library::electrical::vorlage(key)?;
    def.id.clear();
    def.name.clear();
    def.article_group.clear();
    def.stamp = 0;
    def.role = d.role;
    def.family = d.family_with(letter);
    Some(def)
}

/// A field in words (tag → Kennzeichen).
pub fn field_label(field: &Field) -> &'static str {
    match field {
        Field::Tag => "Kennzeichen",
        Field::Type => "Typ",
        Field::Desc => "Bezeichnung",
        Field::Place => "Ort",
        Field::Location => "Lage / Verweis",
        Field::Text(1) => "Text 1",
        Field::Text(2) => "Text 2",
        Field::Text(3) => "Text 3",
        Field::Text(4) => "Text 4",
        Field::Note => "Bemerkung",
        _ => "Text",
    }
}

/// Fields the editor offers.
pub const FIELDS: &[Field] = &[Field::Tag, Field::Type, Field::Desc, Field::Place, Field::Location, Field::Text(1), Field::Text(2), Field::Text(3), Field::Text(4), Field::Note];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_template_that_meets_its_own_rules() {
        for d in KINDS {
            let s = template(d.key, "").unwrap_or_else(|| panic!("Vorlage fehlt: {}", d.key));
            assert_eq!(of(s.role, &s.family).map(|(x, _)| x.key), Some(d.key), "{}", d.key);
            for f in d.fields {
                assert!(s.fields.iter().any(|x| x.field == *f), "{}: Feld {f:?} fehlt", d.key);
            }
            assert!(s.pins.len() >= d.pins.0 && d.pins.1.is_none_or(|m| s.pins.len() <= m), "{}: {} Anschlüsse", d.key, s.pins.len());
            assert!(s.frame[2] > 0.0 && s.frame[3] > 0.0, "{}: Rahmen", d.key);
            assert!(s.id.is_empty() && s.name.is_empty() && s.article_group.is_empty(), "{}", d.key);
        }
    }

    #[test]
    fn the_letter_is_read_and_set() {
        let f = Family::new;
        assert_eq!(of(Role::Main, &f("Ger_M")).map(|(d, l)| (d.key, l)), Some(("geraet", "M".to_string())));
        assert_eq!(of(Role::Main, &f("Kon_Q")).map(|(d, l)| (d.key, l)), Some(("hauptelement", "Q".to_string())));
        assert_eq!(of(Role::Part, &f("Kle_X")).map(|(d, _)| d.key), Some("klemme.folgende"));
        assert_eq!(of(Role::Linked, &f("Kon_NC")).map(|(d, _)| d.key), Some("schliesser"));
        assert_eq!(of(Role::Other, &f("")).map(|(d, _)| d.key), Some("grafik"));
        assert!(of(Role::Main, &f("Ger_")).is_none() && of(Role::Main, &f("Quatsch")).is_none() && of(Role::Part, &f("Ger_M")).is_none());
        let g = def_of("geraet").unwrap();
        assert_eq!(g.family_with("y"), f("Ger_Y"));
        assert_eq!(g.family_with("12"), f("Ger_B"));
        assert_eq!(template("hauptelement", "S").unwrap().family, f("Kon_S"));
        // the coil brings its contact mirror
        assert!(!template("hauptelement", "").unwrap().slots.is_empty());
    }

    #[test]
    fn every_offered_field_has_a_name() {
        assert!(FIELDS.iter().all(|f| field_label(f) != "Text"), "{FIELDS:?}");
        assert_eq!(field_label(&Field::Text(1)), "Text 1");
    }
}
