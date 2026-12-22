//! Whether a candidate device fits what a request names explicitly: its role, its signal and how it acts (modulating or
//! on/off). Finding candidates (catalogue, library) is separate; this only judges one candidate. An explicit property is
//! satisfied only by a confirmed value equal to it: a different value, an unconfirmed one (a draft article, an estimated
//! device type) or none at all never satisfies it.

use kxmodel::{FieldKind, Signal};
use schemars::JsonSchema;
use serde::Deserialize;
use std::fmt;

/// How an actuator follows its signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Variant {
    /// stetig: follows an analogue signal (0–10 V, 4–20 mA)
    Modulating,
    /// auf/zu: two positions
    OnOff,
}

impl Variant {
    pub fn label(self) -> &'static str {
        match self {
            Variant::Modulating => "stetig",
            Variant::OnOff => "Auf/Zu",
        }
    }

    /// How a device with signal `s` acts: analogue voltage or current is modulating, a binary signal on/off; a measuring
    /// resistor says nothing.
    pub fn of_signal(s: Signal) -> Option<Variant> {
        if s.is_binary() {
            Some(Variant::OnOff)
        } else if matches!(s, Signal::V0to10 | Signal::V2to10 | Signal::V0to2p5 | Signal::Vpm10 | Signal::Ma0to20 | Signal::Ma4to20) {
            Some(Variant::Modulating)
        } else {
            None
        }
    }

    /// The variant words of a name or request state (`stetig`, `auf/zu`, `Magnetventil`).
    pub fn in_words(text: &str) -> Option<Variant> {
        let t = text.to_lowercase();
        if ["stetig", "modulierend", "modulating", "proportional"].iter().any(|w| t.contains(w)) {
            Some(Variant::Modulating)
        } else if ["auf/zu", "auf-zu", "auf zu", "on/off", "zweipunkt", "2-punkt", "magnet"].iter().any(|w| t.contains(w)) {
            Some(Variant::OnOff)
        } else {
            None
        }
    }
}

/// The role of a field device in words.
pub fn role_label(r: FieldKind) -> &'static str {
    match r {
        FieldKind::Motor => "Motor",
        FieldKind::Sensor => "Fühler",
        FieldKind::Actuator => "Stellantrieb",
        FieldKind::Heater => "Heizung",
    }
}

/// The role a word of a request means (`Stellventil` an actuator, `Umwälzpumpe` a motor, `Vorlauffühler` a sensor).
pub fn role_in_words(text: &str) -> Option<FieldKind> {
    let t = text.to_lowercase();
    let any = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    if any(&["ventil", "klappe", "antrieb", "stellglied", "schieber"]) {
        Some(FieldKind::Actuator)
    } else if any(&["pumpe", "motor", "ventilator", "lüfter", "gebläse", "verdichter"]) {
        Some(FieldKind::Motor)
    } else if any(&["fühler", "fuehler", "sensor", "thermostat", "pressostat", "wächter", "melder", "schalter"]) {
        Some(FieldKind::Sensor)
    } else if any(&["heizung", "heizregister", "heizstab"]) {
        Some(FieldKind::Heater)
    } else {
        None
    }
}

/// What a request names explicitly for one item. `None`: not asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Requirement {
    pub role: Option<FieldKind>,
    pub signal: Option<Signal>,
    pub variant: Option<Variant>,
}

impl Requirement {
    /// From the words of the request (`Fühler PT1000`, `Stellventil stetig`) and its explicit fields, which win.
    pub fn of(words: &str, signal: Option<Signal>, variant: Option<Variant>) -> Requirement {
        Requirement { role: role_in_words(words), signal: signal.or_else(|| Signal::parse_loose(words)), variant: variant.or_else(|| Variant::in_words(words)) }
    }

    /// Names a technical property (signal or variant): only then the evidence of a candidate counts.
    pub fn is_technical(&self) -> bool {
        self.signal.is_some() || self.variant.is_some()
    }
}

/// A value of a candidate and where it comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct Fact<T> {
    pub value: T,
    /// where it is written (`Artikel QAE2120`, `Symbol „Fühler PT100“`)
    pub source: String,
    /// stored or read from a data sheet and released; a draft or an estimate is not
    pub confirmed: bool,
}

impl<T> Fact<T> {
    pub fn confirmed(value: T, source: impl Into<String>) -> Fact<T> {
        Fact { value, source: source.into(), confirmed: true }
    }

    pub fn unconfirmed(value: T, source: impl Into<String>) -> Fact<T> {
        Fact { value, source: source.into(), confirmed: false }
    }
}

/// A device that could be placed for an item, with what is known of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// as a person names it (`Artikel QAE2120 als „Fühler“`)
    pub name: String,
    pub role: Option<Fact<FieldKind>>,
    pub signal: Option<Fact<Signal>>,
    pub variant: Option<Fact<Variant>>,
}

/// A property of a requirement the candidate does not satisfy.
#[derive(Clone, Debug, PartialEq)]
pub enum Unmet {
    /// the candidate has another value
    Differs { wanted: String, found: String, source: String },
    /// the candidate has the value, but not confirmed
    Unconfirmed { wanted: String, source: String },
    /// nothing says it
    Unknown { wanted: String, candidate: String },
}

impl fmt::Display for Unmet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unmet::Differs { wanted, found, source } => write!(f, "verlangt {wanted}, {source} ist {found}"),
            Unmet::Unconfirmed { wanted, source } => write!(f, "verlangt {wanted}, {source} nennt es nur unbestätigt"),
            Unmet::Unknown { wanted, candidate } => write!(f, "verlangt {wanted}, für {candidate} ist das nicht belegt"),
        }
    }
}

fn judge<T: PartialEq + Copy>(wanted: Option<T>, fact: &Option<Fact<T>>, label: impl Fn(T) -> String, candidate: &str, out: &mut Vec<Unmet>) {
    let Some(w) = wanted else { return };
    match fact {
        Some(f) if f.value != w => out.push(Unmet::Differs { wanted: label(w), found: label(f.value), source: f.source.clone() }),
        Some(f) if !f.confirmed => out.push(Unmet::Unconfirmed { wanted: label(w), source: f.source.clone() }),
        Some(_) => {}
        None => out.push(Unmet::Unknown { wanted: label(w), candidate: candidate.to_string() }),
    }
}

/// Whether `c` satisfies every property `r` names; else what it does not satisfy.
pub fn check(r: &Requirement, c: &Candidate) -> Result<(), Vec<Unmet>> {
    let mut out = Vec::new();
    judge(r.role, &c.role, |x| role_label(x).to_string(), &c.name, &mut out);
    judge(r.signal, &c.signal, |x| x.label().to_string(), &c.name, &mut out);
    judge(r.variant, &c.variant, |x| x.label().to_string(), &c.name, &mut out);
    if out.is_empty() {
        Ok(())
    } else {
        Err(out)
    }
}

/// What proves each property `r` names in `c`, as `Pt1000: Artikel X`; empty when `c` does not satisfy `r`.
pub fn evidence(r: &Requirement, c: &Candidate) -> Vec<String> {
    if check(r, c).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let (Some(_), Some(f)) = (r.role, &c.role) {
        out.push(format!("{}: {}", role_label(f.value), f.source));
    }
    if let (Some(_), Some(f)) = (r.signal, &c.signal) {
        out.push(format!("{}: {}", f.value.label(), f.source));
    }
    if let (Some(_), Some(f)) = (r.variant, &c.variant) {
        out.push(format!("{}: {}", f.value.label(), f.source));
    }
    out
}

/// The unmet properties as one sentence.
pub fn text(unmet: &[Unmet]) -> String {
    unmet.iter().map(|u| u.to_string()).collect::<Vec<_>>().join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sensor(signal: Option<Fact<Signal>>) -> Candidate {
        Candidate { name: "Fühler".into(), role: Some(Fact::confirmed(FieldKind::Sensor, "Symbol „Fühler“")), signal, variant: None }
    }

    #[test]
    fn pt100_does_not_satisfy_pt1000() {
        let r = Requirement::of("Fühler PT1000", None, None);
        assert_eq!((r.role, r.signal), (Some(FieldKind::Sensor), Some(Signal::Pt1000)));
        let e = check(&r, &sensor(Some(Fact::confirmed(Signal::Pt100, "Symbol „Fühler PT100“")))).unwrap_err();
        assert_eq!(text(&e), "verlangt Pt1000, Symbol „Fühler PT100“ ist Pt100");
    }

    #[test]
    fn an_unconfirmed_or_missing_value_never_satisfies() {
        let r = Requirement::of("Fühler PT1000", None, None);
        assert!(matches!(check(&r, &sensor(Some(Fact::unconfirmed(Signal::Pt1000, "Artikel X (Entwurf)")))).unwrap_err()[..], [Unmet::Unconfirmed { .. }]));
        assert!(matches!(check(&r, &sensor(None)).unwrap_err()[..], [Unmet::Unknown { .. }]));
        assert_eq!(check(&r, &sensor(Some(Fact::confirmed(Signal::Pt1000, "Artikel X")))), Ok(()));
        assert_eq!(evidence(&r, &sensor(Some(Fact::confirmed(Signal::Pt1000, "Artikel X")))), ["Fühler: Symbol „Fühler“", "Pt1000: Artikel X"]);
        assert!(evidence(&r, &sensor(None)).is_empty(), "no evidence for what does not satisfy");
    }

    #[test]
    fn an_on_off_valve_does_not_satisfy_a_modulating_request() {
        let r = Requirement::of("Stellventil", Some(Signal::V0to10), Some(Variant::Modulating));
        let valve = Candidate {
            name: "Magnetventil ext.".into(),
            role: Some(Fact::confirmed(FieldKind::Actuator, "Symbol")),
            signal: None,
            variant: Some(Fact::confirmed(Variant::OnOff, "Symbol „Magnetventil ext.“")),
        };
        let e = check(&r, &valve).unwrap_err();
        assert_eq!(e.len(), 2, "{}", text(&e));
        assert!(text(&e).contains("verlangt stetig, Symbol „Magnetventil ext.“ ist Auf/Zu"), "{}", text(&e));
        assert_eq!(Variant::in_words("Magnetventil ext."), Some(Variant::OnOff));
        assert_eq!(Variant::of_signal(Signal::V2to10), Some(Variant::Modulating));
        assert_eq!(Variant::of_signal(Signal::V0to10), Some(Variant::Modulating));
    }

    #[test]
    fn a_sensor_article_does_not_satisfy_a_valve_request() {
        let r = Requirement::of("Stellventil", None, None);
        assert!(!r.is_technical());
        assert!(text(&check(&r, &sensor(None)).unwrap_err()).contains("verlangt Stellantrieb"));
    }
}
