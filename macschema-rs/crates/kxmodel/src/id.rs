//! Feste Kennungen (Regel M1 in `docs/kloxy-engine-plan.md`, Abschnitt 3.6).
//!
//! Die Fachlogik vergleicht, speichert und sortiert Kennungen, rechnet aber nie mit ihnen. Was die Zahl bedeutet, weiss
//! nur der Adapter eines Formats. Eine `ElementId` bleibt dem Element, solange das Blatt offen ist, auch wenn davor
//! Elemente gelöscht oder eingefügt werden (Etappe E2); den Platz in der Zeichenreihenfolge nennt `Sheet::pos_of`.
//! Eine `PlacementId` ist in EWF der Symboldatensatz (`Sym`), eine `DeviceId` das Kennzeichen (`Ken`).

/// Kennung eines Elements auf einem Blatt (Gerät, Text, Leitung, Verbindungspunkt …). Die Ordnung ist die Reihenfolge, in
/// der die Elemente entstanden sind, nicht die Zeichenreihenfolge (die nennt `Sheet::pos_of`). Mit dem Merkmal `serde`
/// geht sie als Zahl über die Leitung (Oberfläche, Handles der KI).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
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

/// Als Zahl, wie die Oberfläche und die KI sie sehen (`msformat::model::handle`).
impl std::fmt::Display for ElementId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Kennung einer Darstellung im Projekt (Spule, Kontakt, Klemme, Prinzipsymbol), gleich auf allen Blättern: das Symbol
/// und die Texte der Darstellung tragen sie. Welches Gerät sie zeigt, sagt `Devices::device_of`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
pub struct PlacementId(i64);

impl PlacementId {
    /// Nur für den Adapter eines Formats.
    pub const fn from_i64(n: i64) -> PlacementId {
        PlacementId(n)
    }

    /// Nur für den Adapter eines Formats.
    pub const fn as_i64(self) -> i64 {
        self.0
    }
}

/// Kennung eines Geräts im Projekt (Regel M3): ein Kennzeichen mit allen seinen Darstellungen auf allen Blättern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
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

/// Als Zahl, wie sie in Schlüsseln der Begleitdatei steht (`#SYM12`).
impl std::fmt::Display for PlacementId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Als Zahl, wie sie in Schlüsseln der Begleitdatei steht (`#KEN3`).
impl std::fmt::Display for DeviceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Gegenstück zu `Display`: die Zahl, wie sie in Befehlsargumenten steht (`sym=12`); Rand zählt nicht.
impl std::str::FromStr for PlacementId {
    type Err = std::num::ParseIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.trim().parse().map(PlacementId)
    }
}

/// Gegenstück zu `Display` (`ken=3`); Rand zählt nicht.
impl std::str::FromStr for DeviceId {
    type Err = std::num::ParseIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.trim().parse().map(DeviceId)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_read_back_what_they_print() {
        let p = PlacementId::from_i64(12);
        assert_eq!(p.to_string().parse::<PlacementId>(), Ok(p));
        assert_eq!(" 3 ".parse::<DeviceId>(), Ok(DeviceId::from_i64(3)));
        assert!("x".parse::<PlacementId>().is_err());
    }
}
