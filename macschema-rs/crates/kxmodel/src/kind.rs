//! Was ein Gerät ist: Symbolart (EWF `kind`, z. B. `MGer_M`) gelesen als Rolle, Familie und Kennbuchstabe, daraus die
//! Klasse, mit der die Fachlogik arbeitet. Und welche Texte ein Gerät haben kann.

/// Rolle des Symbols im Gerät (erster Buchstabe der Symbolart).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// `M…`: Hauptsymbol, trägt das Kennzeichen (die erste Klemme einer Leiste, die Spule, der Motor)
    Main,
    /// `m…`: Teilsymbol desselben Geräts (weitere Klemmen einer Leiste, weitere Adern eines Kabels)
    Part,
    /// `L…`: Darstellung eines Geräts an anderer Stelle (Kontakt eines Schützes, Kasten im Prinzipschema, SPS-Box)
    Linked,
    /// `l…`: Teil einer Darstellung (Verweise der Schienen, Kanalzeilen)
    LinkedPart,
    /// alles andere
    Other,
}

/// Symbolart in ihren Teilen: `MGer_M` = Rolle `Main`, Familie `Ger`, Kennbuchstabe `M`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KindCode {
    pub role: Role,
    /// `Ger`, `Kon`, `Kle`, `Kab`, `Abb`, `Mod`, `Zus` …
    pub family: String,
    /// nach dem Unterstrich: `M`, `X`, `K`, `inp`, `nxt` …
    pub letter: String,
    /// die Symbolart, wie sie im Blatt steht (ohne Leerzeichen)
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
        let (family, letter) = match rest.split_once('_') {
            Some((f, l)) => (f.to_string(), l.to_string()),
            None => (rest.to_string(), String::new()),
        };
        KindCode { role, family, letter, raw }
    }

    /// Teil eines Geräts, das sein Kennzeichen beim Hauptsymbol hat.
    pub fn is_part(&self) -> bool {
        matches!(self.role, Role::Part | Role::LinkedPart)
    }
}

/// Art eines Feldgeräts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldKind {
    /// `Ger_M`: Motor, Pumpe, Ventilator
    Motor,
    /// `Ger_B`, `Ger_R`: Fühler, Wächter, Messwiderstand
    Sensor,
    /// `Ger_Y`: Ventil, Stellantrieb, Klappe
    Actuator,
    /// `Ger_E`: Heizung, Leuchte
    Heater,
}

/// Wozu ein Gerät da ist: die Einteilung, mit der Blattaufbau, Feldabgang, Prüfungen und KI arbeiten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// Klemme (`Kle_X`)
    Terminal,
    /// Kabel oder Kabelader (`Kab_W`)
    Cable,
    /// Sicherung, Leitungsschutz, Motorschutz (`Ger_F`, `Kon_Q`, `Kon_F`)
    Protection,
    /// Spule eines Schützes oder Relais (`Kon_K`)
    Coil,
    /// Schalter, Taster, Kontakt (`Kon_S`, `Kon_NS`, `Kon_L1` …)
    Switch,
    /// Feldgerät
    Field(FieldKind),
    /// Ein- oder Ausgang einer SPS im Feldschema (`Abb_inp`, `Abb_out`)
    PlcChannel,
    /// SPS-Karte, Station (`Mod_…`)
    PlcModule,
    /// Unterbrechungsstelle, Verweis auf ein anderes Blatt (`Abb_prv`, `Abb_nxt`, `Abb` …)
    Break,
    /// anderes Gerät (`Ger_Q` Hauptschalter, `Ger_T` Netzteil, `Ger` Kasten, `Zus` Zusatz …)
    Other,
}

impl Class {
    pub fn of(code: &KindCode) -> Class {
        let (f, l) = (code.family.as_str(), code.letter.as_str());
        match (f, l) {
            ("Kle", _) => Class::Terminal,
            ("Kab", _) => Class::Cable,
            ("Ger", "F") | ("Kon", "Q") | ("Kon", "F") => Class::Protection,
            ("Kon", "K") => Class::Coil,
            ("Kon", _) => Class::Switch,
            ("Ger", "M") => Class::Field(FieldKind::Motor),
            ("Ger", "B") | ("Ger", "R") => Class::Field(FieldKind::Sensor),
            ("Ger", "Y") => Class::Field(FieldKind::Actuator),
            ("Ger", "E") => Class::Field(FieldKind::Heater),
            ("Abb", "inp") | ("Abb", "out") => Class::PlcChannel,
            ("Abb", _) => Class::Break,
            ("Mod", _) => Class::PlcModule,
            _ => Class::Other,
        }
    }

    pub fn is_field(self) -> bool {
        matches!(self, Class::Field(_))
    }
}

/// Text eines Geräts (EWF `sKen`, `sTyp` …).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    /// Kennzeichen (`sKen`)
    Tag,
    /// Typ / Artikel (`sTyp`)
    Type,
    /// Bezeichnung (`sBez`)
    Desc,
    /// Text 1 / AKS (`sTx1`), Text 2, Text 3
    Text(u8),
    /// Ort (`sOrt`)
    Place,
    /// Lage / Querverweis (`sLge`)
    Location,
    /// Anschluss (`sAns`)
    Pin,
    /// Bemerkung (`sBem`)
    Note,
    /// Quelle / Verweisziel (`sQue`)
    Source,
    /// Potential / Punkt (`sPnt`)
    Point,
    /// eine andere Textart, wie im Blatt
    Other(String),
}

impl Field {
    /// Textart aus der Objektart eines Gerätetexts; `None`, wenn es keiner ist.
    pub fn of(kind: &str) -> Option<Field> {
        let k = kind.trim();
        if !(k.len() == 4 && k.starts_with('s')) {
            return None;
        }
        Some(match k {
            "sKen" => Field::Tag,
            "sTyp" => Field::Type,
            "sBez" => Field::Desc,
            "sTx1" => Field::Text(1),
            "sTx2" => Field::Text(2),
            "sTx3" => Field::Text(3),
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

    /// Die Objektart in EWF (für Schreibwege, die noch Rohzeilen brauchen).
    pub fn code(&self) -> String {
        match self {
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
            Field::Other(s) => s.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_kinds_become_classes() {
        let c = |k: &str| Class::of(&KindCode::parse(k));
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
        assert_eq!(c("LGer"), Class::Other);
        assert_eq!(c("MGer_T"), Class::Other);
        let k = KindCode::parse("mKab_W");
        assert_eq!((k.role, k.family.as_str(), k.letter.as_str(), k.is_part()), (Role::Part, "Kab", "W", true));
    }

    #[test]
    fn device_texts_have_a_field() {
        assert_eq!(Field::of("sKen"), Some(Field::Tag));
        assert_eq!(Field::of("sTx2"), Some(Field::Text(2)));
        assert_eq!(Field::of("sXyz"), Some(Field::Other("sXyz".into())));
        assert_eq!(Field::of("Symb"), None);
        assert_eq!(Field::of("Text"), None);
        for f in ["sKen", "sTyp", "sBez", "sTx1", "sOrt", "sLge", "sAns", "sBem", "sQue", "sPnt"] {
            assert_eq!(Field::of(f).unwrap().code(), f);
        }
    }
}
