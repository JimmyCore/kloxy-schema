//! Signals: the I/O class of a channel or data point (DI/DO/AI/AO) and the electrical signal on it (0–10 V, Pt1000,
//! 24 VDC …). One type for the whole engine: PLC module data, the plant model, channels and field devices use it.
//!
//! Codes are stable (they are stored in project files and data records): `0-10V`, `4-20mA`, `Pt1000`, `DI24` …

use std::fmt;

/// I/O class of a channel or data point (ISO 16484-3 near: binary/analogue, input/output).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum IoClass {
    #[cfg_attr(feature = "serde", serde(rename = "DI"))]
    Di,
    #[cfg_attr(feature = "serde", serde(rename = "DO"))]
    Do,
    #[cfg_attr(feature = "serde", serde(rename = "AI"))]
    Ai,
    #[cfg_attr(feature = "serde", serde(rename = "AO"))]
    Ao,
}

impl IoClass {
    pub const ALL: [IoClass; 4] = [IoClass::Di, IoClass::Do, IoClass::Ai, IoClass::Ao];

    pub fn code(self) -> &'static str {
        match self {
            IoClass::Di => "DI",
            IoClass::Do => "DO",
            IoClass::Ai => "AI",
            IoClass::Ao => "AO",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            IoClass::Di => "Digitaleingang",
            IoClass::Do => "Digitalausgang",
            IoClass::Ai => "Analogeingang",
            IoClass::Ao => "Analogausgang",
        }
    }

    /// A class code (`DI`, `BO`, German `AE` …), case and spaces ignored.
    pub fn parse(s: &str) -> Option<IoClass> {
        match s.trim().to_ascii_uppercase().as_str() {
            "DI" | "BI" | "DE" => Some(IoClass::Di),
            "DO" | "BO" | "DA" => Some(IoClass::Do),
            "AI" | "AE" => Some(IoClass::Ai),
            "AO" | "AA" => Some(IoClass::Ao),
            _ => None,
        }
    }

    /// The class a channel name stands for: letters followed by a number (`DI3`, `AI 1`, `UI2`, `RO1`, `E4`, `Q0`).
    /// Universal inputs and outputs count as analogue, relay outputs as digital, `E`/`I` and `A`/`Q` (German and IEC
    /// PLC addresses) as digital. `None` without a number or for other letters.
    pub fn of_channel_name(name: &str) -> Option<IoClass> {
        let n: String = name.trim().to_ascii_uppercase().split_whitespace().collect();
        let digits = n.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        if !digits.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        match &n[..n.len() - digits.len()] {
            "UI" => Some(IoClass::Ai),
            "UO" => Some(IoClass::Ao),
            "RO" | "A" | "Q" => Some(IoClass::Do),
            "E" | "I" => Some(IoClass::Di),
            letters => IoClass::parse(letters),
        }
    }

    pub fn is_input(self) -> bool {
        matches!(self, IoClass::Di | IoClass::Ai)
    }
}

impl fmt::Display for IoClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// Electrical signal of a channel or a field device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Signal {
    /// digital input 24 VDC
    #[cfg_attr(feature = "serde", serde(rename = "DI24"))]
    Di24,
    /// digital input 12 VDC
    #[cfg_attr(feature = "serde", serde(rename = "DI12"))]
    Di12,
    /// digital input 5 VDC
    #[cfg_attr(feature = "serde", serde(rename = "DI5"))]
    Di5,
    /// digital input 48 VDC
    #[cfg_attr(feature = "serde", serde(rename = "DI48"))]
    Di48,
    /// digital input 115/230 VAC
    #[cfg_attr(feature = "serde", serde(rename = "DI230AC"))]
    Di230Ac,
    /// potential-free contact on a universal input
    #[cfg_attr(feature = "serde", serde(rename = "KONTAKT"))]
    Contact,
    /// transistor output 24 VDC
    #[cfg_attr(feature = "serde", serde(rename = "DO24"))]
    Do24,
    /// relay contact
    #[cfg_attr(feature = "serde", serde(rename = "REL"))]
    Relay,
    /// triac output 24/230 VAC
    #[cfg_attr(feature = "serde", serde(rename = "TRIAC"))]
    Triac,
    #[cfg_attr(feature = "serde", serde(rename = "0-10V"))]
    V0to10,
    #[cfg_attr(feature = "serde", serde(rename = "0-2.5V"))]
    V0to2p5,
    #[cfg_attr(feature = "serde", serde(rename = "+-10V"))]
    Vpm10,
    #[cfg_attr(feature = "serde", serde(rename = "0-20mA"))]
    Ma0to20,
    #[cfg_attr(feature = "serde", serde(rename = "4-20mA"))]
    Ma4to20,
    #[cfg_attr(feature = "serde", serde(rename = "Pt1000"))]
    Pt1000,
    #[cfg_attr(feature = "serde", serde(rename = "Pt500"))]
    Pt500,
    #[cfg_attr(feature = "serde", serde(rename = "Pt100"))]
    Pt100,
    #[cfg_attr(feature = "serde", serde(rename = "Ni1000"))]
    Ni1000,
    #[cfg_attr(feature = "serde", serde(rename = "Ni1000LS"))]
    Ni1000Ls,
    #[cfg_attr(feature = "serde", serde(rename = "Ni100"))]
    Ni100,
    #[cfg_attr(feature = "serde", serde(rename = "NTC10k"))]
    Ntc10k,
    #[cfg_attr(feature = "serde", serde(rename = "NTC20k"))]
    Ntc20k,
    /// resistance 0…2500 Ω
    #[cfg_attr(feature = "serde", serde(rename = "R2500"))]
    R2500,
    /// resistance 0…300 kΩ
    #[cfg_attr(feature = "serde", serde(rename = "R300k"))]
    R300k,
    #[cfg_attr(feature = "serde", serde(rename = "2-10V"))]
    V2to10,
}

impl Signal {
    pub const ALL: [Signal; 25] = [
        Signal::Di24,
        Signal::Di12,
        Signal::Di5,
        Signal::Di48,
        Signal::Di230Ac,
        Signal::Contact,
        Signal::Do24,
        Signal::Relay,
        Signal::Triac,
        Signal::V0to10,
        Signal::V2to10,
        Signal::V0to2p5,
        Signal::Vpm10,
        Signal::Ma0to20,
        Signal::Ma4to20,
        Signal::Pt1000,
        Signal::Pt500,
        Signal::Pt100,
        Signal::Ni1000,
        Signal::Ni1000Ls,
        Signal::Ni100,
        Signal::Ntc10k,
        Signal::Ntc20k,
        Signal::R2500,
        Signal::R300k,
    ];

    /// Stable code as stored in files.
    pub fn code(self) -> &'static str {
        match self {
            Signal::Di24 => "DI24",
            Signal::Di12 => "DI12",
            Signal::Di5 => "DI5",
            Signal::Di48 => "DI48",
            Signal::Di230Ac => "DI230AC",
            Signal::Contact => "KONTAKT",
            Signal::Do24 => "DO24",
            Signal::Relay => "REL",
            Signal::Triac => "TRIAC",
            Signal::V0to10 => "0-10V",
            Signal::V2to10 => "2-10V",
            Signal::V0to2p5 => "0-2.5V",
            Signal::Vpm10 => "+-10V",
            Signal::Ma0to20 => "0-20mA",
            Signal::Ma4to20 => "4-20mA",
            Signal::Pt1000 => "Pt1000",
            Signal::Pt500 => "Pt500",
            Signal::Pt100 => "Pt100",
            Signal::Ni1000 => "Ni1000",
            Signal::Ni1000Ls => "Ni1000LS",
            Signal::Ni100 => "Ni100",
            Signal::Ntc10k => "NTC10k",
            Signal::Ntc20k => "NTC20k",
            Signal::R2500 => "R2500",
            Signal::R300k => "R300k",
        }
    }

    /// Text for drawings and lists.
    pub fn label(self) -> &'static str {
        match self {
            Signal::Di24 => "24 VDC",
            Signal::Di12 => "12 VDC",
            Signal::Di5 => "5 VDC",
            Signal::Di48 => "48 VDC",
            Signal::Di230Ac => "115/230 VAC",
            Signal::Contact => "potentialfrei",
            Signal::Do24 => "24 VDC",
            Signal::Relay => "Relais",
            Signal::Triac => "Triac",
            Signal::V0to10 => "0–10 V",
            Signal::V2to10 => "2–10 V",
            Signal::V0to2p5 => "0–2,5 V",
            Signal::Vpm10 => "±10 V",
            Signal::Ma0to20 => "0–20 mA",
            Signal::Ma4to20 => "4–20 mA",
            Signal::Pt1000 => "Pt1000",
            Signal::Pt500 => "Pt500",
            Signal::Pt100 => "Pt100",
            Signal::Ni1000 => "Ni1000",
            Signal::Ni1000Ls => "Ni1000 L&S",
            Signal::Ni100 => "Ni100",
            Signal::Ntc10k => "NTC10k",
            Signal::Ntc20k => "NTC20k",
            Signal::R2500 => "0–2500 Ω",
            Signal::R300k => "0–300 kΩ",
        }
    }

    pub fn from_code(code: &str) -> Option<Signal> {
        Signal::ALL.into_iter().find(|s| s.code().eq_ignore_ascii_case(code.trim()))
    }

    /// Binary signal (DI/DO side)?
    pub fn is_binary(self) -> bool {
        matches!(self, Signal::Di24 | Signal::Di12 | Signal::Di5 | Signal::Di48 | Signal::Di230Ac | Signal::Contact | Signal::Do24 | Signal::Relay | Signal::Triac)
    }

    /// Classes this signal can carry. Voltages and currents exist as input and as output.
    pub fn classes(self) -> &'static [IoClass] {
        match self {
            Signal::Di24 | Signal::Di12 | Signal::Di5 | Signal::Di48 | Signal::Di230Ac | Signal::Contact => &[IoClass::Di],
            Signal::Do24 | Signal::Relay | Signal::Triac => &[IoClass::Do],
            Signal::V0to10 | Signal::V2to10 | Signal::V0to2p5 | Signal::Vpm10 | Signal::Ma0to20 | Signal::Ma4to20 => &[IoClass::Ai, IoClass::Ao],
            _ => &[IoClass::Ai],
        }
    }

    /// Whether a channel offering `self` can serve a device that needs `need`. Equal signals always fit;
    /// a few are covered by a wider range of the same kind (a 4–20 mA sensor on a 0–20 mA input, a
    /// potential-free contact on a 24 VDC input that supplies it). Never across kinds.
    pub fn covers(self, need: Signal) -> bool {
        if self == need {
            return true;
        }
        matches!(
            (self, need),
            (Signal::Ma0to20, Signal::Ma4to20)
                | (Signal::Vpm10, Signal::V0to10)
                | (Signal::Di24, Signal::Contact)
                | (Signal::R300k, Signal::Ntc10k)
                | (Signal::R300k, Signal::Ntc20k)
                | (Signal::R2500, Signal::Pt1000)
                | (Signal::R2500, Signal::Ni1000)
        )
    }

    /// Reads the free signal text of an article (`0…10 V`, `4-20mA`, `Pt 1000`, `24 VDC`, `potentialfrei` …).
    /// Returns `None` when the text names no known signal.
    pub fn parse_loose(text: &str) -> Option<Signal> {
        let t: String = text.to_lowercase().replace(['…', '–', '—'], "-").replace("...", "-").replace(',', ".").chars().filter(|c| !c.is_whitespace()).collect();
        if t.is_empty() {
            return None;
        }
        if let Some(s) = Signal::from_code(&t) {
            return Some(s);
        }
        let has = |p: &str| t.contains(p);
        if has("ni1000l") {
            return Some(Signal::Ni1000Ls);
        }
        for (p, s) in
            [("pt1000", Signal::Pt1000), ("pt500", Signal::Pt500), ("pt100", Signal::Pt100), ("ni1000", Signal::Ni1000), ("ni100", Signal::Ni100), ("ntc10", Signal::Ntc10k), ("ntc20", Signal::Ntc20k)]
        {
            if has(p) {
                return Some(s);
            }
        }
        if has("4-20ma") {
            return Some(Signal::Ma4to20);
        }
        if has("0-20ma") {
            return Some(Signal::Ma0to20);
        }
        if has("±10v") || has("+-10v") || has("-10-10v") || has("-10-+10v") {
            return Some(Signal::Vpm10);
        }
        let range = |span: &str| t.match_indices(span).any(|(i, _)| !t[..i].ends_with(|c: char| c.is_ascii_digit() || c == '.'));
        if range("2-10v") {
            return (!range("0-10v")).then_some(Signal::V2to10);
        }
        if range("0-10v") || t == "10v" {
            return Some(Signal::V0to10);
        }
        if has("0-2.5v") {
            return Some(Signal::V0to2p5);
        }
        if has("potentialfrei") || has("potential-frei") || has("pot.frei") || has("kontakt") || has("dry") {
            return Some(Signal::Contact);
        }
        if has("relais") || has("relay") {
            return Some(Signal::Relay);
        }
        if has("triac") {
            return Some(Signal::Triac);
        }
        if has("230vac") || has("230v") || has("115vac") {
            return Some(Signal::Di230Ac);
        }
        if has("24vdc") || has("24v") {
            return Some(Signal::Di24);
        }
        None
    }
}

impl fmt::Display for Signal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_names_give_their_class() {
        let c = IoClass::of_channel_name;
        assert_eq!(c("DI3"), Some(IoClass::Di));
        assert_eq!(c("ai 1"), Some(IoClass::Ai));
        assert_eq!(c("UI2"), Some(IoClass::Ai));
        assert_eq!(c("UO1"), Some(IoClass::Ao));
        assert_eq!(c("RO1"), Some(IoClass::Do));
        assert_eq!((c("E4"), c("A1"), c("Q0"), c("I7")), (Some(IoClass::Di), Some(IoClass::Do), Some(IoClass::Do), Some(IoClass::Di)));
        assert_eq!((c("DI"), c("L1"), c("13"), c("")), (None, None, None, None));
    }

    #[test]
    fn signal_codes_read_back_and_loose_texts_are_understood() {
        for s in Signal::ALL {
            assert_eq!(Signal::from_code(s.code()), Some(s));
        }
        assert_eq!(Signal::parse_loose("0…10 V"), Some(Signal::V0to10));
        assert_eq!(Signal::parse_loose("Y 2…10 V"), Some(Signal::V2to10));
        assert_eq!(Signal::parse_loose("0-10 V / 2-10 V"), None);
        assert_eq!(Signal::parse_loose("12-10 V"), None);
        assert!(!Signal::V0to10.covers(Signal::V2to10));
        assert!(!Signal::V2to10.covers(Signal::V0to10));
        assert_eq!(Signal::parse_loose("Pt 1000"), Some(Signal::Pt1000));
        assert_eq!(Signal::parse_loose("SPS DP (Pot.frei) NO"), Some(Signal::Contact));
        assert_eq!(Signal::parse_loose("Störung"), None);
        assert!(Signal::Ma0to20.covers(Signal::Ma4to20) && !Signal::Ma4to20.covers(Signal::V0to10));
    }
}
