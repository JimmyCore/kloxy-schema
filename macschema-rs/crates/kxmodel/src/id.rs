//! Feste Kennungen (Regel M1 in `docs/kloxy-engine-plan.md`, Abschnitt 3.6).
//!
//! Die Fachlogik vergleicht, speichert und sortiert Kennungen, rechnet aber nie mit ihnen. Was die Zahl bedeutet, weiss
//! nur der Adapter eines Formats: In EWF ist eine `ElementId` heute noch der Platz in der Objektliste des Blatts
//! (`msformat::model::pos`), eine `DeviceId` der Symboldatensatz. Ändert sich das (Etappe E2), ändert sich der Adapter,
//! nicht die Fachlogik.

/// Kennung eines Elements auf einem Blatt (Gerät, Text, Leitung, Verbindungspunkt …). Die Ordnung ist die
/// Zeichenreihenfolge auf dem Blatt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementId(u32);

impl ElementId {
    /// Nur für den Adapter eines Formats.
    pub const fn from_u32(n: u32) -> ElementId {
        ElementId(n)
    }

    /// Nur für den Adapter eines Formats.
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}

/// Kennung eines Geräts im Projekt, gleich auf allen Blättern: Kennzeichen, Texte und Darstellungen desselben Geräts
/// tragen sie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceId(i64);

impl DeviceId {
    /// Nur für den Adapter eines Formats.
    pub const fn from_i64(n: i64) -> DeviceId {
        DeviceId(n)
    }

    /// Nur für den Adapter eines Formats.
    pub const fn as_i64(self) -> i64 {
        self.0
    }
}
