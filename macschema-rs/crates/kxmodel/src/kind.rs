//! Was ein Gerät ist: seine Klasse (Klemme, Motor, Schutz …), mit der die Fachlogik arbeitet, seine Rolle als
//! Darstellung, und welche Texte ein Gerät haben kann. Wie ein Format diese Werte schreibt (EWF: Symbolart `MGer_M`,
//! Objektart `sKen`), weiss nur sein Adapter (`msformat::model`).

/// Rolle einer Darstellung im Gerät.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    /// Hauptsymbol, trägt das Kennzeichen (die erste Klemme einer Leiste, die Spule, der Motor)
    Main,
    /// Teilsymbol desselben Geräts (weitere Klemmen einer Leiste, weitere Adern eines Kabels)
    Part,
    /// Darstellung eines Geräts an anderer Stelle (Kontakt eines Schützes, Kasten im Prinzipschema, SPS-Box)
    Linked,
    /// Teil einer Darstellung (Verweise der Schienen, Kanalzeilen einer SPS-Karte)
    LinkedPart,
    /// alles andere
    #[default]
    Other,
}

impl Role {
    /// Teil eines Geräts, das sein Kennzeichen beim Hauptsymbol hat.
    pub fn is_part(self) -> bool {
        matches!(self, Role::Part | Role::LinkedPart)
    }
}

/// Art eines Feldgeräts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldKind {
    /// Motor, Pumpe, Ventilator
    Motor,
    /// Fühler, Wächter, Messwiderstand
    Sensor,
    /// Ventil, Stellantrieb, Klappe
    Actuator,
    /// Heizung, Leuchte
    Heater,
}

/// Wozu ein Gerät da ist: die Einteilung, mit der Blattaufbau, Feldabgang, Prüfungen und KI arbeiten.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Class {
    /// Klemme
    Terminal,
    /// Kabel oder Kabelader
    Cable,
    /// Sicherung, Leitungsschutz, Motorschutz
    Protection,
    /// Spule eines Schützes oder Relais
    Coil,
    /// Schalter, Taster, Kontakt
    Switch,
    /// Feldgerät
    Field(FieldKind),
    /// Ein- oder Ausgang einer SPS im Feldschema
    PlcChannel,
    /// SPS-Karte, CPU, Kanalzeile einer Karte
    PlcModule,
    /// Unterbrechungsstelle, Verweis auf ein anderes Blatt
    Break,
    /// anderes Gerät: Hauptschalter, Netzteil, Kasten, Träger
    Equipment,
    /// alles andere (Zusatz, Grafik mit Symbolart …)
    #[default]
    Other,
}

impl Class {
    pub fn is_field(self) -> bool {
        matches!(self, Class::Field(_))
    }

    /// Verweis (SPS-Kanal oder Unterbrechungsstelle): zeigt ein Signal oder eine Leitung, die anderswo weitergeht.
    pub fn is_reference(self) -> bool {
        matches!(self, Class::PlcChannel | Class::Break)
    }
}

/// Ausrichtung eines Texts in seinem Rahmen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Text eines Geräts.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    /// Kennzeichen
    Tag,
    /// Typ / Artikel
    Type,
    /// Bezeichnung
    Desc,
    /// Text 1 (AKS), Text 2, Text 3 …
    Text(u8),
    /// Ort
    Place,
    /// Lage / Querverweis
    Location,
    /// Anschluss
    Pin,
    /// Bemerkung
    Note,
    /// Quelle / Verweisziel
    Source,
    /// Potential / Punkt
    Point,
    /// gewöhnlicher Text im Symbol (ohne Textart), z. B. die Beschriftung eines Anschlusses
    Label,
    /// eine andere Textart, Name wie gelesen
    Other(String),
}
