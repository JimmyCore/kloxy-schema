//! Typed attributes of the objects of a schematic: what a sheet is, which potential a net carries, cross-section and
//! colour of a conductor, the kind of a signal. Every value says where it comes from ([`Origin`]): set in kloxy,
//! stored in the file, following from a fixed rule of the format, or estimated. A format that cannot store an
//! attribute leaves it empty instead of pretending.

use crate::{IoClass, Signal};

/// Where a value comes from, from the strongest claim to the weakest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Origin {
    /// set by the user or a tool on the object itself
    Set,
    /// read as stored in the file
    Stored,
    /// follows from a fixed rule of the format (e.g. wire ends that meet are connected)
    Rule,
    /// estimated from geometry, style or names; may be wrong
    #[default]
    Estimated,
}

/// A value with its origin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Known<T> {
    pub value: T,
    pub origin: Origin,
}

impl<T> Known<T> {
    pub fn new(value: T, origin: Origin) -> Known<T> {
        Known { value, origin }
    }

    pub fn set(value: T) -> Known<T> {
        Known::new(value, Origin::Set)
    }

    pub fn stored(value: T) -> Known<T> {
        Known::new(value, Origin::Stored)
    }

    pub fn rule(value: T) -> Known<T> {
        Known::new(value, Origin::Rule)
    }

    pub fn estimated(value: T) -> Known<T> {
        Known::new(value, Origin::Estimated)
    }

    pub fn is_estimated(&self) -> bool {
        self.origin == Origin::Estimated
    }
}

/// What a sheet is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SheetKind {
    /// wiring diagram: devices, wires, terminals
    #[default]
    Electrical,
    /// principle diagram: plant symbols, pipes and ducts, no wires
    Principle,
    /// list sheet: terminal plan, parts list, cabinet view
    List,
}

/// Distances below the terminal line of a sheet: down to the cables and down to the pins of the field devices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetBands {
    pub cable: f64,
    pub device: f64,
}

/// Kind of a terminal in a strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TerminalKind {
    /// feed-through terminal
    #[default]
    Through,
    /// disconnect terminal
    Disconnect,
    /// fuse terminal
    Fuse,
    /// protective earth terminal
    PE,
    /// neutral terminal
    N,
}

/// Kind of a potential.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PotentialKind {
    L1,
    L2,
    L3,
    /// neutral
    N,
    /// protective earth
    PE,
    /// combined protective earth and neutral
    PEN,
    /// positive side of a DC supply (L+, +24 V)
    DcPlus,
    /// reference side of a DC supply (L−, M, 0 V)
    DcZero,
    /// any other named potential (control voltage, signal)
    Other,
}

impl PotentialKind {
    /// The kind a potential name stands for (`L1`, `N`, `PE`, `L+`, `+24V`, `0V`, `M`). `None` for an empty name.
    /// Names that say nothing about the kind give `Other`.
    pub fn from_name(name: &str) -> Option<PotentialKind> {
        let n: String = name.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
        if n.is_empty() {
            return None;
        }
        let kind = match n.as_str() {
            "L1" => PotentialKind::L1,
            "L2" => PotentialKind::L2,
            "L3" => PotentialKind::L3,
            "N" => PotentialKind::N,
            "PE" => PotentialKind::PE,
            "PEN" => PotentialKind::PEN,
            "L+" => PotentialKind::DcPlus,
            "L-" | "L−" | "M" | "0V" | "GND" => PotentialKind::DcZero,
            _ if n.starts_with('+') && volts_in(&n).is_some() => PotentialKind::DcPlus,
            _ if n.ends_with("VDC") || n.ends_with("V=") || n.ends_with("VDC+") => PotentialKind::DcPlus,
            _ => PotentialKind::Other,
        };
        Some(kind)
    }
}

/// The voltage written in a name (`24V`, `+24 V DC`, `230V`), if any.
pub fn volts_in(name: &str) -> Option<f64> {
    let up = name.to_uppercase();
    let at = up.find('V')?;
    let digits: String = up[..at].chars().rev().skip_while(|c| c.is_whitespace()).take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    let digits: String = digits.chars().rev().collect::<String>().replace(',', ".");
    digits.parse::<f64>().ok()
}

/// A potential: what a net carries, set once at its source and carried through the net.
#[derive(Clone, Debug, PartialEq)]
pub struct Potential {
    /// name as written (`L1`, `24V DC`)
    pub name: Known<String>,
    pub kind: Known<PotentialKind>,
    pub volts: Option<Known<f64>>,
}

impl Potential {
    /// A potential read from a stored name; kind and voltage are estimated from the name.
    pub fn from_stored_name(name: &str) -> Option<Potential> {
        let kind = PotentialKind::from_name(name)?;
        let volts = volts_in(name).or(match kind {
            PotentialKind::L1 | PotentialKind::L2 | PotentialKind::L3 => Some(230.0),
            PotentialKind::N | PotentialKind::PE | PotentialKind::PEN | PotentialKind::DcZero => Some(0.0),
            _ => None,
        });
        Some(Potential { name: Known::stored(name.trim().to_string()), kind: Known::estimated(kind), volts: volts.map(Known::estimated) })
    }
}

/// A core of a cable: its number in the cable and what is known of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Core {
    /// number of the core in the cable (`1`, `2` …)
    pub name: String,
    pub color: Option<Known<CoreColor>>,
    pub cross_section_mm2: Option<Known<f64>>,
    pub usage: Option<Known<CoreUse>>,
}

/// What a core is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoreUse {
    Phase,
    Neutral,
    /// protective earth
    Protective,
    Signal,
    /// not connected, kept in reserve
    Spare,
}

impl CoreUse {
    pub const ALL: [CoreUse; 5] = [CoreUse::Phase, CoreUse::Neutral, CoreUse::Protective, CoreUse::Signal, CoreUse::Spare];

    /// The code a file stores (`phase`, `pe` …).
    pub fn code(self) -> &'static str {
        match self {
            CoreUse::Phase => "phase",
            CoreUse::Neutral => "neutral",
            CoreUse::Protective => "pe",
            CoreUse::Signal => "signal",
            CoreUse::Spare => "spare",
        }
    }

    pub fn from_code(code: &str) -> Option<CoreUse> {
        CoreUse::ALL.into_iter().find(|u| u.code() == code.trim())
    }
}

/// Core colour after IEC 60757.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoreColor {
    Black,
    Brown,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Violet,
    Grey,
    White,
    Pink,
    Turquoise,
    GreenYellow,
}

impl CoreColor {
    /// The colour of an IEC 60757 code (`BK`, `BU`, `GNYE`, also `GN-YE`).
    pub fn from_code(code: &str) -> Option<CoreColor> {
        let c: String = code.chars().filter(|c| c.is_ascii_alphabetic()).collect::<String>().to_uppercase();
        Some(match c.as_str() {
            "BK" => CoreColor::Black,
            "BN" => CoreColor::Brown,
            "RD" => CoreColor::Red,
            "OG" => CoreColor::Orange,
            "YE" => CoreColor::Yellow,
            "GN" => CoreColor::Green,
            "BU" => CoreColor::Blue,
            "VT" => CoreColor::Violet,
            "GY" => CoreColor::Grey,
            "WH" => CoreColor::White,
            "PK" => CoreColor::Pink,
            "TQ" => CoreColor::Turquoise,
            "GNYE" => CoreColor::GreenYellow,
            _ => return None,
        })
    }

    /// The IEC 60757 code.
    pub fn code(self) -> &'static str {
        match self {
            CoreColor::Black => "BK",
            CoreColor::Brown => "BN",
            CoreColor::Red => "RD",
            CoreColor::Orange => "OG",
            CoreColor::Yellow => "YE",
            CoreColor::Green => "GN",
            CoreColor::Blue => "BU",
            CoreColor::Violet => "VT",
            CoreColor::Grey => "GY",
            CoreColor::White => "WH",
            CoreColor::Pink => "PK",
            CoreColor::Turquoise => "TQ",
            CoreColor::GreenYellow => "GNYE",
        }
    }
}

/// Attributes of a PLC channel (a channel row of a card or its box in the field schematic). Empty where the format
/// stores nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChannelAttrs {
    /// address as written, e.g. `AS1.Slot11.DI00`
    pub address: Option<Known<String>>,
    pub class: Option<Known<IoClass>>,
    pub signal: Option<Known<Signal>>,
}

/// Attributes of a conductor. Empty where the format stores nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConductorAttrs {
    pub cross_section_mm2: Option<Known<f64>>,
    pub color: Option<Known<CoreColor>>,
    /// the cable core that carries the conductor, as assigned; a core symbol drawn on it says the same
    pub core: Option<Known<CoreRef>>,
}

/// A core of a cable: the cable and the name of the core (`1`, `BN`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CoreRef {
    pub cable: crate::CableId,
    pub core: String,
}

/// Attributes of a cable: type data and where it runs. Empty where the format stores nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CableAttrs {
    /// article (type designation) as written, e.g. `NYM-J 5x2,5`
    pub article: Option<Known<String>>,
    /// text shown at the cable, e.g. `5x2,5`
    pub text: Option<Known<String>>,
    /// number of cores of the cable (not only the drawn ones)
    pub cores: Option<Known<u32>>,
    pub cross_section_mm2: Option<Known<f64>>,
    pub shielded: Option<Known<bool>>,
    pub outer_diameter_mm: Option<Known<f64>>,
    pub from: Option<Known<CableEnd>>,
    pub to: Option<Known<CableEnd>>,
    pub length_m: Option<Known<f64>>,
    /// how it is laid, e.g. `Kabeltrasse`, `UP-Rohr`
    pub laying: Option<Known<String>>,
    /// what it is for, e.g. `Speisung`, `Fühler`
    pub purpose: Option<Known<String>>,
}

/// Where a cable starts or ends: a device (a terminal strip is one too) or a place of the plant.
#[derive(Clone, Debug, PartialEq)]
pub enum CableEnd {
    Device(crate::DeviceId),
    /// location code without prefix (`UV1`)
    Place(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potential_names_give_their_kind_and_voltage() {
        let k = |n: &str| PotentialKind::from_name(n);
        assert_eq!(k("L1"), Some(PotentialKind::L1));
        assert_eq!(k(" pe "), Some(PotentialKind::PE));
        assert_eq!(k("N"), Some(PotentialKind::N));
        assert_eq!(k("L+"), Some(PotentialKind::DcPlus));
        assert_eq!(k("+24V"), Some(PotentialKind::DcPlus));
        assert_eq!(k("24 V DC"), Some(PotentialKind::DcPlus));
        assert_eq!(k("0V"), Some(PotentialKind::DcZero));
        assert_eq!(k("M"), Some(PotentialKind::DcZero));
        assert_eq!(k("Steuerspannung"), Some(PotentialKind::Other));
        assert_eq!(k("  "), None);
        assert_eq!(volts_in("+24 V DC"), Some(24.0));
        assert_eq!(volts_in("230V"), Some(230.0));
        assert_eq!(volts_in("L1"), None);

        let p = Potential::from_stored_name("L2").unwrap();
        assert_eq!((p.name.value.as_str(), p.name.origin), ("L2", Origin::Stored));
        assert_eq!(p.kind, Known::estimated(PotentialKind::L2));
        assert_eq!(p.volts, Some(Known::estimated(230.0)));
        assert_eq!(Potential::from_stored_name("+24V").and_then(|p| p.volts).map(|v| v.value), Some(24.0));
    }

    #[test]
    fn core_colours_read_back_their_code() {
        for c in [CoreColor::Black, CoreColor::Blue, CoreColor::GreenYellow] {
            assert_eq!(CoreColor::from_code(c.code()), Some(c));
        }
        assert_eq!(CoreColor::from_code("gn-ye"), Some(CoreColor::GreenYellow));
        assert_eq!(CoreColor::from_code("XX"), None);
    }

    #[test]
    fn origins_are_ordered_from_strong_to_weak() {
        assert!(Origin::Set < Origin::Stored && Origin::Stored < Origin::Rule && Origin::Rule < Origin::Estimated);
        assert!(Known::estimated(1).is_estimated() && !Known::stored(1).is_estimated());
    }
}
