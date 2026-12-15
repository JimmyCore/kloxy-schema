//! The vocabulary of symbol kinds and object kinds that the files, the AI tools and the UI name things by: symbol kinds
//! and their classes, object kinds of device texts and lists.

use crate::{Class, DevPart, ElementId, Family, Field, FieldKind, FormKind, ListOf, Role, ShapeKind, Sheet, What};

/// Symbol kind in its parts: `MGer_M` = role `Main`, group `Ger`, letter `M`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct KindCode {
    pub role: Role,
    /// `Ger`, `Kon`, `Kle`, `Kab`, `Abb`, `Mod`, `Zus` …
    pub group: String,
    /// after the underscore: `M`, `X`, `K`, `inp`, `nxt` …
    pub letter: String,
    /// the symbol kind as it is on the sheet (without spaces)
    pub raw: String,
}

impl KindCode {
    pub fn parse(kind: &str) -> KindCode {
        let raw = kind.trim().to_string();
        let mut chars = raw.chars();
        let role = match chars.next() {
            Some('M') => Role::Main,
            Some('m') => Role::Part,
            Some('L') => Role::Linked,
            Some('l') => Role::LinkedPart,
            _ => Role::Other,
        };
        let rest: &str = if role == Role::Other { &raw } else { &raw[1..] };
        let (group, letter) = match rest.split_once('_') {
            Some((f, l)) => (f.to_string(), l.to_string()),
            None => (rest.to_string(), String::new()),
        };
        KindCode { role, group, letter, raw }
    }

    /// Family of the symbol: the kind without its role (`mKle_X` and `MKle_X` are `Kle_X`).
    pub fn family(&self) -> Family {
        Family::new(if self.role == Role::Other { &self.raw } else { &self.raw[1..] })
    }

    /// Class of the device.
    pub fn class(&self) -> Class {
        match (self.group.as_str(), self.letter.as_str()) {
            ("Kle", _) => Class::Terminal,
            ("Kab", _) => Class::Cable,
            ("Ger", "F") | ("Kon", "Q") | ("Kon", "F") => Class::Protection,
            ("Kon", "K") => Class::Coil,
            ("Kon", _) => Class::Switch,
            ("Ger", "M") => Class::Field(FieldKind::Motor),
            ("Ger", "B") | ("Ger", "R") => Class::Field(FieldKind::Sensor),
            ("Ger", "Y") => Class::Field(FieldKind::Actuator),
            ("Ger", "E") => Class::Field(FieldKind::Heater),
            ("Ger", _) => Class::Equipment,
            ("Abb", "inp") | ("Abb", "out") => Class::PlcChannel,
            ("Abb", _) => Class::Break,
            ("Mod", _) => Class::PlcModule,
            _ => Class::Other,
        }
    }
}

/// Is the form field `key` (the key of a `FormKind::Field`) the title of the sheet?
pub fn is_title_field(key: &str) -> bool {
    key == "Pge_tit_0"
}

/// Field of a device text from its object kind (`sKen` …); `None` if it is none.
pub fn field_from_kind(kind: &str) -> Option<Field> {
    let k = kind.trim();
    if k == "Text" {
        return Some(Field::Label);
    }
    if !(k.len() == 4 && k.starts_with('s')) {
        return None;
    }
    Some(match k {
        "sKen" => Field::Tag,
        "sTyp" => Field::Type,
        "sBez" => Field::Desc,
        "sOrt" => Field::Place,
        "sLge" => Field::Location,
        "sAns" => Field::Pin,
        "sBem" => Field::Note,
        "sQue" => Field::Source,
        "sPnt" => Field::Point,
        other => match other.strip_prefix("sTx").and_then(|n| n.parse::<u8>().ok()) {
            Some(n) => Field::Text(n),
            None => Field::Other(other.to_string()),
        },
    })
}

/// Object kind of a field in EWF (`sKen` …), for write paths that still need raw lines.
pub fn field_kind(f: &Field) -> String {
    match f {
        Field::Tag => "sKen".into(),
        Field::Type => "sTyp".into(),
        Field::Desc => "sBez".into(),
        Field::Text(n) => format!("sTx{n}"),
        Field::Place => "sOrt".into(),
        Field::Location => "sLge".into(),
        Field::Pin => "sAns".into(),
        Field::Note => "sBem".into(),
        Field::Source => "sQue".into(),
        Field::Point => "sPnt".into(),
        Field::Label => "Text".into(),
        Field::Other(s) => s.clone(),
    }
}

/// Class and role of a symbol kind (`MGer_M`: a field device, the main symbol).
pub fn class_and_role(kind: &str) -> (Class, Role) {
    let c = KindCode::parse(kind);
    (c.class(), c.role)
}

/// What a list enumerates, from the family of its kind (`Kle_box_col_row` → `Kle`).
pub fn list_of(kind: &str) -> ListOf {
    match kind.trim().split('_').next().unwrap_or("") {
        "Pge" => ListOf::Pages,
        "Stk" => ListOf::Parts,
        "Kle" => ListOf::Terminals,
        "Kab" => ListOf::Cables,
        "Dev" => ListOf::Cabinet,
        _ => ListOf::Other,
    }
}

/// The kind of a symbol that stands for a device in a principle schematic once it is linked.
pub const SUB_KIND: &str = "LGer";

/// Same group: `MGer_M` and `MGer_B` are compatible, `MGer_M` and `MKon_K` are not. Principle symbols (no kind in
/// the library, `LGer` once linked to a device) replace each other.
pub fn compatible(old_kind: &str, new_kind: &str) -> bool {
    let (a, b) = (old_kind.trim(), new_kind.trim());
    let principle = |k: &str| k.is_empty() || k == SUB_KIND;
    if principle(a) && principle(b) {
        return true;
    }
    let (ka, kb) = (KindCode::parse(a), KindCode::parse(b));
    crate::placing::same_group((ka.role, &ka.family()), (kb.role, &kb.family()))
}

/// The symbol kind a device of this role and family has (`MGer_M`): the inverse of reading it.
pub fn kind_of(role: Role, family: &Family) -> String {
    let letter = match role {
        Role::Main => "M",
        Role::Part => "m",
        Role::Linked => "L",
        Role::LinkedPart => "l",
        Role::Other => "",
    };
    format!("{letter}{}", family.as_str())
}

/// Name of the object kind in EWF, stable over reading and writing (for hit lists, jump marks and the AI tools):
/// `Symb`, `SBeg`, `SEnd`, the field of a device text (`sKen` …), `Line`, `Point`, `Text`, `Feld`,
/// `Logo`, `Form` …
pub fn kind_name(m: &Sheet, id: ElementId) -> String {
    match m.what(id) {
        What::Form => match m.form_items.iter().find(|f| f.id == id).map(|f| &f.kind) {
            Some(FormKind::Field(_)) => "Feld".into(),
            Some(FormKind::Logo) => "Logo".into(),
            _ => "Form".into(),
        },
        What::Device { dev, part } => match part {
            DevPart::Symbol => "Symb".into(),
            DevPart::Text(f) => field_kind(f),
            DevPart::Frame if m.devices.get(*dev).is_some_and(|d| d.last() == id) => "SEnd".into(),
            DevPart::Frame => "SBeg".into(),
            DevPart::Other => "Teil".into(),
        },
        What::Wire(_) | What::Line(_) => "Line".into(),
        What::Junction(_) => "Point".into(),
        What::Text(_) => "Text".into(),
        What::Loose(i) => m.loose_texts.get(*i).map(|t| field_kind(&t.field)).unwrap_or_default(),
        What::Shape(i) => match m.shapes.get(*i).map(|s| &s.kind) {
            Some(ShapeKind::Rect) => "Rect".into(),
            Some(ShapeKind::RoundRect) => "RRect".into(),
            Some(ShapeKind::Oval) => "Oval".into(),
            Some(ShapeKind::Poly) => "Poly".into(),
            Some(ShapeKind::Arc) => "Arc".into(),
            Some(ShapeKind::Arrow) => "Line_arr".into(),
            _ => "Shape".into(),
        },
        What::Graphic(_) => "Pict".into(),
        What::Table => "List".into(),
        What::Other => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_kinds_become_classes() {
        let c = |k: &str| KindCode::parse(k).class();
        assert_eq!(c("MKle_X"), Class::Terminal);
        assert_eq!(c("mKle_X"), Class::Terminal);
        assert_eq!(c("MKab_W"), Class::Cable);
        assert_eq!(c(" MGer_M "), Class::Field(FieldKind::Motor));
        assert_eq!(c("MGer_R"), Class::Field(FieldKind::Sensor));
        assert_eq!(c("MGer_B"), Class::Field(FieldKind::Sensor));
        assert_eq!(c("MGer_Y"), Class::Field(FieldKind::Actuator));
        assert_eq!(c("MGer_E"), Class::Field(FieldKind::Heater));
        assert_eq!(c("MGer_F"), Class::Protection);
        assert_eq!(c("mGer_F"), Class::Protection);
        assert_eq!(c("MKon_Q"), Class::Protection);
        assert_eq!(c("MKon_K"), Class::Coil);
        assert_eq!(c("LKon_NS"), Class::Switch);
        assert_eq!(c("LAbb_inp"), Class::PlcChannel);
        assert_eq!(c("lAbb_nxt"), Class::Break);
        assert_eq!(c("MMod_D"), Class::PlcModule);
        assert_eq!(c("LGer"), Class::Equipment);
        assert_eq!(c("MGer_T"), Class::Equipment);
        assert_eq!(c("MZus"), Class::Other);
        let k = KindCode::parse("mKab_W");
        assert_eq!((k.role, k.group.as_str(), k.letter.as_str(), k.role.is_part()), (Role::Part, "Kab", "W", true));
        assert_eq!((k.family(), KindCode::parse("MKab_W").family(), KindCode::parse("MZus").family()), (Family::new("Kab_W"), Family::new("Kab_W"), Family::new("Zus")));
    }

    #[test]
    fn device_texts_have_a_field() {
        assert_eq!(field_from_kind("sKen"), Some(Field::Tag));
        assert_eq!(field_from_kind("sTx2"), Some(Field::Text(2)));
        assert_eq!(field_from_kind("sTx4"), Some(Field::Text(4)));
        assert_eq!(field_from_kind("sXyz"), Some(Field::Other("sXyz".into())));
        assert_eq!(field_from_kind("Text"), Some(Field::Label));
        assert_eq!(field_from_kind("Symb"), None);
        for f in ["sKen", "sTyp", "sBez", "sTx1", "sTx4", "sOrt", "sLge", "sAns", "sBem", "sQue", "sPnt", "Text"] {
            assert_eq!(field_kind(&field_from_kind(f).unwrap()), f);
        }
    }
}
