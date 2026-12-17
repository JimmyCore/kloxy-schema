//! The shape every engineering answer of an agent tool has: what it found, by stable id, at which revision of the
//! project, what it could not follow to the end and where the question named more than one object.
//!
//! A [`Ref`] never names a position. Its text form is what the model reads and writes back:
//!
//! | Ref | Text | Id |
//! |---|---|---|
//! | project object | `plant:3`, `data_point:12` | `kxproject::ObjectId` with its kind code |
//! | element of a sheet | `el:7:318` | sheet id (not its number) and element id (the handle `get_page` shows) |
//! | device | `dev:44` | `kxmodel::DeviceId` |
//! | cable | `cab:7` | `kxmodel::CableId` |
//!
//! A [`Revision`] says what an answer was read from. A write tool takes the revision it was given as its base and,
//! when something it touches changed since, returns [`Stale`] instead of applying.

use kxmodel::{CableId, DeviceId, ElementId, SheetId};
use kxproject::ObjectId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// A stable reference to something of the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ref {
    /// an object of the project file (plant, aggregate, data point, station, bus device …)
    Object(ObjectId),
    /// an element of a sheet: a device placement, a pin, a wire, a text
    Element {
        sheet: SheetId,
        id: ElementId,
    },
    Device(DeviceId),
    Cable(CableId),
}

impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ref::Object(o) => write!(f, "{}", o.code()),
            Ref::Element { sheet, id } => write!(f, "el:{}:{}", sheet.as_u32(), kxmodel::handle(*id)),
            Ref::Device(d) => write!(f, "dev:{d}"),
            Ref::Cable(c) => write!(f, "cab:{c}"),
        }
    }
}

impl FromStr for Ref {
    type Err = String;

    fn from_str(s: &str) -> Result<Ref, String> {
        let t = s.trim();
        let bad = || format!("«{t}» ist keine Referenz wie «plant:3», «el:7:318», «dev:44» oder «cab:7».");
        let (kind, rest) = t.split_once(':').ok_or_else(bad)?;
        let positive = |n: &str| n.parse::<i64>().ok().filter(|n| *n > 0);
        match kind {
            "el" => {
                let (sheet, id) = rest.split_once(':').ok_or_else(bad)?;
                let sheet = sheet.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(bad)?;
                let id = id.parse::<u64>().ok().and_then(kxmodel::from_handle).ok_or_else(bad)?;
                Ok(Ref::Element { sheet: SheetId::from_u32(sheet), id })
            }
            "dev" => positive(rest).map(|n| Ref::Device(DeviceId::from_i64(n))).ok_or_else(bad),
            "cab" => positive(rest).map(|n| Ref::Cable(CableId::from_i64(n))).ok_or_else(bad),
            _ => ObjectId::from_code(t).map(Ref::Object).ok_or_else(bad),
        }
    }
}

impl Serialize for Ref {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Ref {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Ref, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for Ref {
    fn schema_name() -> String {
        "Ref".into()
    }

    fn json_schema(g: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
        let mut s = String::json_schema(g).into_object();
        s.metadata().description = Some("Referenz wie plant:3, el:7:318 (Blatt-Id:Handle), dev:44 oder cab:7".into());
        s.into()
    }
}

/// What an answer was read from: counters that rise when the part changes, compared only for equality.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Revision {
    /// the objects of the project file
    pub project: u64,
    /// the sheets the answer read, by id, ascending
    pub sheets: Vec<(SheetId, u64)>,
    /// the company catalogue
    pub catalog: u64,
    /// the company standard and its rules
    pub rules: u64,
}

impl Revision {
    /// Notes the revision of a sheet read; each sheet once.
    pub fn read_sheet(&mut self, sheet: SheetId, rev: u64) {
        match self.sheets.binary_search_by_key(&sheet, |s| s.0) {
            Ok(i) => self.sheets[i].1 = rev,
            Err(i) => self.sheets.insert(i, (sheet, rev)),
        }
    }

    /// The revision of a sheet, when it was read.
    pub fn sheet(&self, sheet: SheetId) -> Option<u64> {
        self.sheets.binary_search_by_key(&sheet, |s| s.0).ok().map(|i| self.sheets[i].1)
    }

    /// The sheets read in `self` whose revision differs in `now` (or that `now` no longer has).
    pub fn changed_sheets(&self, now: &Revision) -> Vec<SheetId> {
        self.sheets.iter().filter(|(id, rev)| now.sheet(*id) != Some(*rev)).map(|(id, _)| *id).collect()
    }

    /// Do both name the same state of everything `self` read?
    pub fn holds_in(&self, now: &Revision) -> bool {
        self.project == now.project && self.catalog == now.catalog && self.rules == now.rules && self.changed_sheets(now).is_empty()
    }
}

/// Why an answer stops at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryKind {
    /// the drawing ends here on purpose, or the question did not ask to follow further
    Intended,
    /// something should go on here and does not (a free wire end, a pin without a wire, a reference without target)
    Missing,
}

/// A place an answer could not or did not follow further.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Boundary {
    pub at: Ref,
    /// what is open there, for the model
    pub what: String,
    pub kind: BoundaryKind,
}

/// A question that named more than one object: nothing is picked, the candidates are listed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Ambiguity {
    pub asked: String,
    pub candidates: Vec<Ref>,
}

/// The answer of an engineering tool.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Answer<T> {
    pub revision: Revision,
    pub items: Vec<T>,
    /// where the answer stops
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<Boundary>,
    /// questions with more than one match
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ambiguous: Vec<Ambiguity>,
}

impl<T> Answer<T> {
    pub fn new(revision: Revision) -> Answer<T> {
        Answer { revision, items: Vec::new(), open: Vec::new(), ambiguous: Vec::new() }
    }
}

/// What a write tool returns instead of applying when its base revision no longer holds: per reference the fields
/// (keys of the project object, or what of an element) that differ from what the base said.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Stale {
    pub changed: Vec<(Ref, Vec<String>)>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxproject::ObjectKind;

    fn refs() -> Vec<Ref> {
        vec![
            Ref::Object(ObjectId::of(ObjectKind::Plant, 3).unwrap()),
            Ref::Object(ObjectId::of(ObjectKind::DataPoint, 12).unwrap()),
            Ref::Element { sheet: SheetId::from_u32(7), id: kxmodel::from_handle(318).unwrap() },
            Ref::Device(DeviceId::from_i64(44)),
            Ref::Cable(CableId::from_i64(7)),
        ]
    }

    #[test]
    fn refs_print_and_parse_both_ways() {
        let text: Vec<String> = refs().iter().map(Ref::to_string).collect();
        assert_eq!(text, ["plant:3", "data_point:12", "el:7:318", "dev:44", "cab:7"]);
        let back: Vec<Ref> = text.iter().map(|t| t.parse().unwrap()).collect();
        assert_eq!(back, refs());
        assert_eq!(" dev:44 ".parse::<Ref>(), Ok(Ref::Device(DeviceId::from_i64(44))));
    }

    #[test]
    fn malformed_refs_are_refused_with_the_forms() {
        for bad in ["", "44", "dev:", "dev:0", "dev:-1", "el:7", "el:0:3", "el:7:0", "el:x:1", "pump:3", "plant:0", "cab:a"] {
            let e = bad.parse::<Ref>().unwrap_err();
            assert!(e.contains("plant:3") && e.contains("el:7:318"), "{bad}: {e}");
        }
    }

    #[test]
    fn answers_go_through_serde_as_text_refs() {
        let mut rev = Revision { project: 4, catalog: 2, rules: 9, ..Revision::default() };
        rev.read_sheet(SheetId::from_u32(9), 3);
        rev.read_sheet(SheetId::from_u32(2), 5);
        rev.read_sheet(SheetId::from_u32(9), 6);
        let mut a: Answer<Ref> = Answer::new(rev);
        a.items = refs();
        a.open.push(Boundary { at: refs()[2], what: "Leitungsende frei".into(), kind: BoundaryKind::Missing });
        a.ambiguous.push(Ambiguity { asked: "R2".into(), candidates: vec![refs()[3], Ref::Device(DeviceId::from_i64(45))] });
        let json = serde_json::to_value(&a).unwrap();
        assert_eq!(json["items"][2], "el:7:318");
        assert_eq!(json["revision"]["sheets"], serde_json::json!([[2, 5], [9, 6]]));
        assert_eq!(json["open"][0]["kind"], "missing");
        assert_eq!(json["ambiguous"][0]["candidates"], serde_json::json!(["dev:44", "dev:45"]));
        let back: Answer<Ref> = serde_json::from_value(json).unwrap();
        assert_eq!(back, a);
        // nothing open, nothing ambiguous: the fields are left out
        let plain = serde_json::to_value(Answer::<Ref>::new(Revision::default())).unwrap();
        assert!(plain.get("open").is_none() && plain.get("ambiguous").is_none());
        let stale = Stale { changed: vec![(refs()[0], vec!["code".into()])] };
        assert_eq!(serde_json::to_value(&stale).unwrap(), serde_json::json!({ "changed": [["plant:3", ["code"]]] }));
    }

    #[test]
    fn a_revision_holds_only_while_what_it_read_is_unchanged() {
        let mut then = Revision { project: 1, catalog: 1, rules: 1, ..Revision::default() };
        then.read_sheet(SheetId::from_u32(2), 5);
        let mut now = then.clone();
        now.read_sheet(SheetId::from_u32(3), 1);
        assert!(then.holds_in(&now), "a sheet read only now does not count");
        now.read_sheet(SheetId::from_u32(2), 6);
        assert_eq!(then.changed_sheets(&now), [SheetId::from_u32(2)]);
        assert!(!then.holds_in(&now));
        let other = Revision { catalog: 2, ..then.clone() };
        assert!(!then.holds_in(&other));
    }
}
