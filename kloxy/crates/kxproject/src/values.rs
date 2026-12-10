//! Plain values of project objects: dates, money, rates, addresses, and the typed value of a field or attribute.

use crate::kinds::{ObjectId, ObjectKind};

/// A calendar day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    /// `None` for a day that does not exist.
    pub fn new(year: u16, month: u8, day: u8) -> Option<Date> {
        let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        (day >= 1 && day <= days).then_some(Date { year, month, day })
    }

    pub fn year(self) -> u16 {
        self.year
    }

    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }
}

/// `2026-12-31` in files.
impl serde::Serialize for Date {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{:04}-{:02}-{:02}", self.year, self.month, self.day))
    }
}

impl<'de> serde::Deserialize<'de> for Date {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(d)?;
        let mut parts = text.split('-').map(|p| p.parse::<u16>().ok());
        let day = match (parts.next().flatten(), parts.next().flatten(), parts.next().flatten(), parts.next()) {
            (Some(y), Some(m), Some(d), None) if m <= 12 && d <= 31 => Date::new(y, m as u8, d as u8),
            _ => None,
        };
        day.ok_or_else(|| serde::de::Error::custom(format!("«{text}» ist kein Datum wie 2026-12-31")))
    }
}

/// Swiss notation `31.12.2026`.
impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}.{:02}.{}", self.day, self.month, self.year)
    }
}

/// An amount in hundredths of the project currency (Rappen, cents), never a float.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Money(pub i64);

/// Swiss notation `1'234.50`.
impl std::fmt::Display for Money {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        let whole = (abs / 100).to_string();
        let mut grouped = String::new();
        for (i, c) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i).is_multiple_of(3) {
                grouped.push('\'');
            }
            grouped.push(c);
        }
        write!(f, "{sign}{grouped}.{:02}", abs % 100)
    }
}

/// A rate in hundredths of a percent: 810 is 8.1 %.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Rate(pub u32);

impl std::fmt::Display for Rate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let whole = self.0 / 100;
        let rest = self.0 % 100;
        match rest {
            0 => write!(f, "{whole} %"),
            r if r % 10 == 0 => write!(f, "{whole}.{} %", r / 10),
            r => write!(f, "{whole}.{r:02} %"),
        }
    }
}

/// A postal address.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Address {
    pub street: String,
    pub postcode: String,
    pub place: String,
    /// canton or region (`BE`, `ZH`, `Bayern`)
    pub region: String,
    /// ISO 3166 code (`CH`, `DE`)
    pub country: String,
}

/// The value of a field or a company-defined attribute.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    Text(String),
    Number(f64),
    Bool(bool),
    Date(Date),
    Money(Money),
    Rate(Rate),
    /// a reference to another object of the project
    Ref(ObjectId),
    Refs(Vec<ObjectId>),
}

/// What an attribute the company defines may hold.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueType {
    Text,
    Number {
        unit: String,
    },
    Bool,
    Date,
    Money,
    /// one of the given texts
    Choice(Vec<String>),
    /// an object of this kind
    Ref(ObjectKind),
}

impl ValueType {
    /// Does `v` fit this type? A reference is checked for its kind only; whether the object exists the project checks.
    pub fn accepts(&self, v: &Value) -> bool {
        match (self, v) {
            (ValueType::Text, Value::Text(_))
            | (ValueType::Number { .. }, Value::Number(_))
            | (ValueType::Bool, Value::Bool(_))
            | (ValueType::Date, Value::Date(_))
            | (ValueType::Money, Value::Money(_)) => true,
            (ValueType::Choice(options), Value::Text(t)) => options.iter().any(|o| o == t),
            (ValueType::Ref(kind), Value::Ref(id)) => id.kind() == *kind,
            _ => false,
        }
    }

    /// German, for messages.
    pub fn label(&self) -> String {
        match self {
            ValueType::Text => "Text".into(),
            ValueType::Number { unit } if unit.is_empty() => "Zahl".into(),
            ValueType::Number { unit } => format!("Zahl in {unit}"),
            ValueType::Bool => "Ja/Nein".into(),
            ValueType::Date => "Datum".into(),
            ValueType::Money => "Betrag".into(),
            ValueType::Choice(options) => format!("eine von: {}", options.join(", ")),
            ValueType::Ref(kind) => format!("Verweis auf {}", kind.label()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_must_exist() {
        assert!(Date::new(2028, 2, 29).is_some());
        assert!(Date::new(2026, 2, 29).is_none());
        assert!(Date::new(2026, 13, 1).is_none());
        assert_eq!(Date::new(2026, 12, 1).map(|d| d.to_string()), Some("01.12.2026".into()));
    }

    #[test]
    fn money_and_rates_print_the_swiss_way() {
        assert_eq!(Money(123_456_789).to_string(), "1'234'567.89");
        assert_eq!(Money(-5).to_string(), "-0.05");
        assert_eq!(Money(100_000).to_string(), "1'000.00");
        assert_eq!(Rate(810).to_string(), "8.1 %");
        assert_eq!(Rate(250).to_string(), "2.5 %");
        assert_eq!(Rate(1000).to_string(), "10 %");
        assert_eq!(Rate(1).to_string(), "0.01 %");
    }

    #[test]
    fn a_choice_accepts_only_its_options() {
        let t = ValueType::Choice(vec!["rot".into(), "blau".into()]);
        assert!(t.accepts(&Value::Text("rot".into())));
        assert!(!t.accepts(&Value::Text("grün".into())));
        assert!(!ValueType::Text.accepts(&Value::Number(1.0)));
    }
}
