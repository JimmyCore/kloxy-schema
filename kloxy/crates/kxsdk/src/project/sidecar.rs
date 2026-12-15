//! kloxy.ai project: data around the EWF schema (project attributes).
//!
//! Stored next to the schema as `<Name>.kx.json` (files of former names are taken over), never inside the
//! `.ewf` folder. Attributes reach the schema only through EWF's own
//! mechanisms (project header `txt/tx1/tx2` and free form fields), so the
//! schema stays a normal EWF project.

use kxewf::session::{Container, Session};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const HEADER_NAMES: [&str; 3] = ["Projektkopf 1 (Pro_0)", "Projektkopf 2 (Pro_1)", "Projektkopf 3 (Pro_2)"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum Target {
    /// kept in the kloxy.ai project only
    #[default]
    None,
    /// project header text 0..2 (`txt`, `tx1`, `tx2`)
    Header(usize),
    /// free form field at this position on all pages with that form
    Field { rect: [f64; 4], label: String },
}

impl Target {
    pub fn describe(&self) -> String {
        match self {
            Target::None => "nur im Projekt".into(),
            Target::Header(i) => HEADER_NAMES.get(*i).copied().unwrap_or("Projektkopf").into(),
            Target::Field { rect, label } => {
                let l = if label.is_empty() { "Feld".to_string() } else { format!("Feld neben „{label}“") };
                format!("{l} ({:.0}/{:.0})", rect[0], rect[1])
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attribute {
    pub label: String,
    pub value: String,
    #[serde(default)]
    pub target: Target,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct KProject {
    pub version: u32,
    /// schema file/folder name (relative to this file)
    pub schema: String,
    pub attributes: Vec<Attribute>,
    /// plant designations: code (e.g. "H12") -> name ("Heizgruppe Nord")
    #[serde(default)]
    pub anlagen: std::collections::BTreeMap<String, String>,
    /// controllers (DDC / PLC) for the data point list: names or tags
    #[serde(default)]
    pub controllers: Vec<String>,
    /// letter profile of the device tags (see `session::designation`)
    #[serde(default)]
    pub tag_profile: String,
    /// hand-set core colours by "cable:core"
    #[serde(default)]
    pub core_colors: std::collections::BTreeMap<String, String>,
    /// wire number settings
    #[serde(default)]
    pub numbering: NumberingCfg,
    /// higher-level function per plant ("0100" → shown as ==0100)
    #[serde(default)]
    pub functions: std::collections::BTreeMap<String, String>,
    /// higher-level location per location ("B1.E2" → shown as ++B1.E2)
    #[serde(default)]
    pub locations: std::collections::BTreeMap<String, String>,
    /// pages written as list sheets, by kind ("devices", "io", "parts")
    #[serde(default)]
    pub table_pages: std::collections::BTreeMap<String, Vec<i64>>,
    /// aggregates of the project (identity + link to the catalog), see `plant`
    #[serde(default)]
    pub plant: crate::plant::aggregates::PlantModel,
    /// the person's choice of the sheet kind by page number (only the pages that are not guessed)
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub sheet_kinds: std::collections::BTreeMap<i64, crate::project::sheetkind::SheetKind>,
    /// Tagging: "pfad" = by page and path, followed live (`Session::apply_path_tags`); empty = sequential
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag_rule: String,
    /// tags given by hand (`Ken` numbers) that the path rule does not touch
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixed_tags: Vec<kxmodel::DeviceId>,
    /// Pattern of the path rule with `{blatt}`, `{bk}` (code letter), `{pfad}`; empty = default "{blatt}{bk}{pfad}" (101M2)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag_pattern: String,
    /// Path rule: give all indices per path anew in reading order (otherwise matching tags like `714W4.2` stay)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tag_reorder: bool,
    /// Path rule: remote terminals in another path become a strip of their own
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tag_split_strips: bool,
    /// Path rule: keep cables sequential (otherwise by path like devices, `290W5`)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tag_cables_serial: bool,
    /// What the project keeps of its PLC besides the drawing and the seats (`kxplc::record`). A file of the earlier shape,
    /// which kept the whole station data, is read into the same record.
    #[serde(default, deserialize_with = "plc_record", skip_serializing_if = "kxmodel::PlcRecord::is_empty")]
    pub plc: kxmodel::PlcRecord,
    /// Terminal plan in the order of insertion (like EWF) instead of by strip and number
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub terminals_ewf_order: bool,
    /// devices supplied by others ("Fremdlieferung"): checked only for what is drawn, not ordered
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub foreign: Vec<kxmodel::DeviceId>,
    /// the project values this schematic last received from its project, to tell its own changes from the project's
    #[serde(default, skip_serializing_if = "super::solution::Received::is_empty")]
    pub received: super::solution::Received,
    /// options of the device type chosen per device (fault signal, 0–10 V input), by option key
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub device_options: Vec<DeviceOptions>,
    /// add-ons mounted on devices (auxiliary contact blocks), by device type id
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addons: Vec<AddOn>,
    /// cards plugged into a slot of a carrier device
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seats: Vec<Seat>,
    /// values of the project's own settings, by key (`kxcore::settings`)
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub settings: std::collections::BTreeMap<String, serde_json::Value>,
    /// the runs of the check pipeline
    #[serde(default, skip_serializing_if = "kxmodel::pipeline::CheckHistory::is_empty")]
    pub checks: kxmodel::pipeline::CheckHistory,
    /// the project articles and data points of a schematic that belongs to no project, as the text of a project file
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub objects: String,
}

/// The PLC record of a project file: the record as it is kept now, or the station data of the earlier shape converted to it.
fn plc_record<'de, D: serde::Deserializer<'de>>(d: D) -> Result<kxmodel::PlcRecord, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    if let Ok(rec) = serde_json::from_value::<kxmodel::PlcRecord>(value.clone()) {
        return Ok(rec);
    }
    let legacy: kxplc::PlcProject = serde_json::from_value(value).map_err(serde::de::Error::custom)?;
    Ok(kxplc::record::record_of_legacy(&legacy, &[]))
}

/// An add-on of the device type `typ` (id) mounted on `carrier`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddOn {
    pub carrier: kxmodel::DeviceId,
    pub typ: String,
}

/// The device `card` plugged into slot `slot` of the device `carrier`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub card: kxmodel::DeviceId,
    pub carrier: kxmodel::DeviceId,
    pub slot: String,
}

/// The options chosen for one device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceOptions {
    pub device: kxmodel::DeviceId,
    pub options: Vec<String>,
}

impl KProject {
    /// What the project keeps of the device besides its tag, in the terms of the model.
    pub fn attrs_of(&self, d: kxmodel::DeviceId) -> kxmodel::DeviceAttrs {
        kxmodel::DeviceAttrs {
            foreign: self.is_foreign(d),
            options: self.options_of(d).to_vec(),
            addons: self.addons_of(d).into_iter().map(String::from).collect(),
            seat: self.seat_of(d).map(|s| (s.carrier, s.slot.clone())),
        }
    }

    /// Replaces what the project keeps of the device besides its tag; returns whether that changed anything.
    pub fn set_attrs(&mut self, d: kxmodel::DeviceId, a: &kxmodel::DeviceAttrs) -> bool {
        let was = self.attrs_of(d);
        if was == *a {
            return false;
        }
        self.set_foreign(d, a.foreign);
        self.device_options.retain(|o| o.device != d);
        if !a.options.is_empty() {
            self.device_options.push(DeviceOptions { device: d, options: a.options.clone() });
        }
        self.addons.retain(|x| x.carrier != d);
        self.addons.extend(a.addons.iter().map(|typ| AddOn { carrier: d, typ: typ.clone() }));
        self.set_seat(d, a.seat.as_ref().map(|(c, s)| (*c, s.as_str())));
        true
    }

    /// Whether the device is supplied by others.
    pub fn is_foreign(&self, d: kxmodel::DeviceId) -> bool {
        self.foreign.contains(&d)
    }

    /// Marks the device as supplied by others or not; returns whether that changed anything.
    pub fn set_foreign(&mut self, d: kxmodel::DeviceId, on: bool) -> bool {
        if on == self.is_foreign(d) {
            return false;
        }
        if on {
            self.foreign.push(d);
        } else {
            self.foreign.retain(|x| *x != d);
        }
        true
    }

    /// The options chosen for the device.
    pub fn options_of(&self, d: kxmodel::DeviceId) -> &[String] {
        self.device_options.iter().find(|o| o.device == d).map(|o| o.options.as_slice()).unwrap_or(&[])
    }

    /// Chooses option `key` for the device or takes it away; returns whether that changed anything. Choosing an
    /// option of a choice (`others`: the other keys of its choice) takes those away.
    pub fn set_option(&mut self, d: kxmodel::DeviceId, key: &str, on: bool, others: &[String]) -> bool {
        let key = key.trim();
        let had = self.options_of(d).iter().any(|k| k.eq_ignore_ascii_case(key));
        if had == on {
            return false;
        }
        let i = match self.device_options.iter().position(|o| o.device == d) {
            Some(i) => i,
            None => {
                self.device_options.push(DeviceOptions { device: d, options: vec![] });
                self.device_options.len() - 1
            }
        };
        let list = &mut self.device_options[i].options;
        // the key itself goes, and when choosing, the other options of its choice
        let gone = |k: &String| k.eq_ignore_ascii_case(key) || (on && others.iter().any(|o| o.eq_ignore_ascii_case(k)));
        list.retain(|k| !gone(k));
        if on {
            list.push(key.to_string());
        }
        if list.is_empty() {
            self.device_options.remove(i);
        }
        true
    }

    /// The add-ons mounted on the device, by device type id, in the order they were mounted.
    pub fn addons_of(&self, d: kxmodel::DeviceId) -> Vec<&str> {
        self.addons.iter().filter(|a| a.carrier == d).map(|a| a.typ.as_str()).collect()
    }

    /// Where the card is plugged in.
    pub fn seat_of(&self, card: kxmodel::DeviceId) -> Option<&Seat> {
        self.seats.iter().find(|s| s.card == card)
    }

    /// Plugs the card into a slot, or takes it out (`None`); returns whether that changed anything.
    pub fn set_seat(&mut self, card: kxmodel::DeviceId, at: Option<(kxmodel::DeviceId, &str)>) -> bool {
        let new = at.map(|(carrier, slot)| Seat { card, carrier, slot: slot.trim().to_string() });
        if self.seat_of(card) == new.as_ref() {
            return false;
        }
        self.seats.retain(|s| s.card != card);
        self.seats.extend(new);
        true
    }

    /// Full reference designation in the order of IEC 81346:
    /// `==function =plant ++location +place -tag`.
    pub fn full_designation(&self, anl: &str, ort: &str, tag: &str) -> String {
        let clean = |s: &str| s.trim().trim_matches(|c| c == '=' || c == '+' || c == '-').to_string();
        let (anl, ort) = (clean(anl), clean(ort));
        let mut s = String::new();
        if let Some(f) = self.functions.get(&anl).map(|f| clean(f)).filter(|f| !f.is_empty()) {
            s.push_str(&format!("=={f}"));
        }
        if !anl.is_empty() {
            s.push_str(&format!("={anl}"));
        }
        if let Some(l) = self.locations.get(&ort).map(|l| clean(l)).filter(|l| !l.is_empty()) {
            s.push_str(&format!("++{l}"));
        }
        if !ort.is_empty() {
            s.push_str(&format!("+{ort}"));
        }
        s.push_str(tag.trim());
        s
    }
}

/// Controller patterns for the data point list: those of the project, else the usual ones.
pub fn io_patterns(kp: Option<&KProject>) -> Vec<String> {
    match kp.map(|k| k.controllers.clone()) {
        Some(c) if !c.is_empty() => c,
        _ => kxewf::session::datapoints::default_patterns(),
    }
}

/// Core colours set by hand (cable:core → colour); without a project none.
pub fn core_overrides(kp: Option<&KProject>) -> std::collections::HashMap<String, String> {
    kp.map(|k| k.core_colors.iter().map(|(a, b)| (a.clone(), b.clone())).collect()).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct NumberingCfg {
    pub prefix: String,
    pub start: i64,
    pub no_names: bool,
}

/// `<parent>/<name>.kx.json` for `<parent>/<name>.ewf` (or a document).
pub fn sidecar_path(schema: &Path) -> PathBuf {
    crate::files::companion_file(schema)
}

pub fn schema_path(s: &Session) -> Option<PathBuf> {
    match &s.container {
        Container::Project(p) => Some(p.dir.clone()),
        Container::Single(f) => Some(f.clone()),
    }
}

impl KProject {
    pub fn load(path: &Path) -> Option<KProject> {
        let d = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&d).ok()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let d = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp~");
        std::fs::write(&tmp, d)?;
        std::fs::rename(&tmp, path)
    }

    /// Default attributes, filled with what the schema already shows.
    pub fn defaults(s: &Session, first_page: i64) -> KProject {
        let attributes = default_attributes(&s.project_header(), &s.free_fields(first_page), s.project().is_some());
        KProject { version: 1, schema: schema_path(s).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default(), attributes, ..Default::default() }
    }

    /// Writes all attributes into the schema. Returns changed texts.
    pub fn apply(&self, s: &mut Session) -> std::io::Result<usize> {
        crate::project::sheetkind::apply(self, s);
        apply_attributes(&self.attributes, s)
    }
}

/// The attributes a project starts with: its three header texts, the customer, and the fields of the form that are
/// labelled as author, checker and standard. Without a project there is no header to write to.
pub fn default_attributes(header: &[String; 3], free: &[kxmodel::form::FreeField], is_project: bool) -> Vec<Attribute> {
    let mut attributes = vec![
        Attribute { label: "Projektnummer".into(), value: header[0].clone(), target: Target::Header(0) },
        Attribute { label: "Projektname".into(), value: header[1].clone(), target: Target::Header(1) },
        Attribute { label: "Zusatz / Web".into(), value: header[2].clone(), target: Target::Header(2) },
        Attribute { label: "Kunde".into(), value: String::new(), target: Target::None },
    ];
    for (label, keys) in [("Bearbeiter", &["Bearb.", "Bearbeitet"][..]), ("Geprüft", &["Gepr.", "Geprüft"][..]), ("Norm", &["Norm"][..])] {
        let f = free.iter().find(|f| keys.contains(&f.label.as_str()));
        attributes.push(Attribute {
            label: label.into(),
            value: f.map(|f| f.text.clone()).unwrap_or_default(),
            target: f.map(|f| Target::Field { rect: f.rect, label: f.label.clone() }).unwrap_or_default(),
        });
    }
    if !is_project {
        for a in attributes.iter_mut() {
            if matches!(a.target, Target::Header(_)) {
                a.target = Target::None;
            }
        }
    }
    attributes
}

/// Writes attributes (project or company) into the schema.
pub fn apply_attributes(attributes: &[Attribute], s: &mut Session) -> std::io::Result<usize> {
    {
        let mut n = 0;
        for a in attributes {
            if let Target::Header(i) = a.target {
                if s.set_project_header(i, a.value.trim())? {
                    n += 1;
                }
            }
        }
        let fields: Vec<([f64; 4], String)> = attributes
            .iter()
            .filter_map(|a| match &a.target {
                Target::Field { rect, .. } => Some((*rect, a.value.trim().to_string())),
                _ => None,
            })
            .collect();
        n += s.apply_field_values(&fields)?;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kxsdk-kp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample() -> KProject {
        let mut kp = KProject {
            version: 1,
            schema: "Anlage.ewf".into(),
            attributes: vec![
                Attribute { label: "Projektname".into(), value: "Querschlepper".into(), target: Target::Header(1) },
                Attribute { label: "Bearbeiter".into(), value: "A. Muster".into(), target: Target::Field { rect: [10.0, 20.0, 30.0, 8.0], label: "Bearb.".into() } },
                Attribute { label: "Kunde".into(), value: "Äpfel & Söhne".into(), target: Target::None },
            ],
            ..Default::default()
        };
        kp.anlagen.insert("H12".into(), "Heizgruppe Nord".into());
        kp.controllers = vec!["DDC1".into(), "SPS2".into()];
        kp.tag_profile = "iec".into();
        kp.core_colors.insert("W1:1".into(), "braun".into());
        kp.numbering = NumberingCfg { prefix: "W".into(), start: 100, no_names: true };
        kp.functions.insert("0100".into(), "Heizung".into());
        kp.locations.insert("B1.E2".into(), "Haus 1".into());
        kp.table_pages.insert("devices".into(), vec![90, 91]);
        kp
    }

    #[test]
    fn patterns_and_core_colours_come_from_the_project_or_the_defaults() {
        let kp = sample();
        assert_eq!(io_patterns(Some(&kp)), ["DDC1", "SPS2"]);
        assert_eq!(io_patterns(None), kxewf::session::datapoints::default_patterns());
        assert_eq!(io_patterns(Some(&KProject::default())), kxewf::session::datapoints::default_patterns());
        assert_eq!(core_overrides(Some(&kp)).get("W1:1").map(String::as_str), Some("braun"));
        assert!(core_overrides(None).is_empty());
    }

    #[test]
    fn save_and_load_roundtrip_in_a_temp_folder() {
        let d = temp("roundtrip");
        let path = d.join("Anlage.kx.json");
        let kp = sample();
        kp.save(&path).unwrap();
        assert!(path.exists());
        assert!(!d.join("Anlage.kx.json.tmp~").exists(), "temp file is renamed away");
        assert!(!path.with_extension("json.tmp~").exists());
        assert_eq!(KProject::load(&path), Some(kp.clone()));
        // saving again replaces the file
        let mut kp2 = kp;
        kp2.attributes.pop();
        kp2.save(&path).unwrap();
        assert_eq!(KProject::load(&path).unwrap().attributes.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_or_broken_files_load_as_none() {
        let d = temp("broken");
        assert!(KProject::load(&d.join("nicht-da.json")).is_none());
        let bad = d.join("kaputt.json");
        std::fs::write(&bad, "{ das ist kein json").unwrap();
        assert!(KProject::load(&bad).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn old_files_without_the_newer_fields_still_load() {
        let d = temp("old");
        let path = d.join("alt.kx.json");
        std::fs::write(&path, r#"{"version":1,"schema":"X.ewf","attributes":[{"label":"Kunde","value":"K"}]}"#).unwrap();
        let kp = KProject::load(&path).unwrap();
        assert_eq!(kp.attributes[0].target, Target::None, "target defaults to none");
        assert!(kp.anlagen.is_empty() && kp.controllers.is_empty() && kp.table_pages.is_empty());
        assert_eq!(kp.numbering, NumberingCfg::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn targets_describe_themselves() {
        assert_eq!(Target::None.describe(), "nur im Projekt");
        assert_eq!(Target::Header(1).describe(), HEADER_NAMES[1]);
        assert_eq!(Target::Header(9).describe(), "Projektkopf");
        assert_eq!(Target::Field { rect: [12.4, 99.6, 1.0, 1.0], label: "Bearb.".into() }.describe(), "Feld neben „Bearb.“ (12/100)");
        assert!(Target::Field { rect: [0.0, 0.0, 1.0, 1.0], label: String::new() }.describe().starts_with("Feld ("));
    }

    #[test]
    fn full_designation_follows_iec_81346() {
        let mut kp = KProject::default();
        assert_eq!(kp.full_designation("H12", "B1.E2", "-K1"), "=H12+B1.E2-K1");
        kp.functions.insert("0100".into(), "Heizung".into());
        kp.locations.insert("B1.E2".into(), "Haus 1".into());
        assert_eq!(kp.full_designation("0100", "B1.E2", "-K1"), "==Heizung=0100++Haus 1+B1.E2-K1");
        // leading signs of the inputs are ignored, empty parts are left out
        assert_eq!(kp.full_designation("=0100", "", "-K1"), "==Heizung=0100-K1");
        assert_eq!(kp.full_designation("", "", " K2 "), "K2");
    }

    #[test]
    fn defaults_and_apply_work_on_a_real_schema() {
        let (_b, mut s) = crate::testutil::open_sample("kproject_apply");
        let first = s.page_list().first().map(|p| p.0).unwrap();
        let mut kp = KProject::defaults(&s, first);
        assert_eq!(kp.version, 1);
        assert_eq!(kp.schema, "Mehrzweckhalle_Nord.ewf");
        assert!(kp.attributes.iter().any(|a| a.label == "Projektnummer" && a.target == Target::Header(0)));
        assert!(kp.attributes.iter().any(|a| a.label == "Kunde" && a.target == Target::None));
        // the header attributes take over what the schema shows now: applying changes nothing
        assert_eq!(kp.apply(&mut s).unwrap(), 0);
        // a new project name reaches the schema once
        let name = kp.attributes.iter_mut().find(|a| a.label == "Projektname").unwrap();
        name.value = "Mehrzweckhalle Neu".into();
        assert_eq!(kp.apply(&mut s).unwrap(), 1);
        assert_eq!(s.project_header()[1], "Mehrzweckhalle Neu");
        assert_eq!(kp.apply(&mut s).unwrap(), 0, "second time: nothing to change");
        assert_eq!(schema_path(&s).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).as_deref(), Some("Mehrzweckhalle_Nord.ewf"));
    }

    #[test]
    fn options_are_chosen_per_device_and_one_of_a_choice_replaces_the_other() {
        let (a, b) = (kxmodel::DeviceId::from_i64(1), kxmodel::DeviceId::from_i64(2));
        let mut kp = KProject::default();
        assert!(kp.set_option(a, "stoermeldung", true, &[]));
        assert!(!kp.set_option(a, "Stoermeldung", true, &[]), "already chosen");
        assert_eq!(kp.options_of(a), ["stoermeldung"]);
        assert!(kp.options_of(b).is_empty());
        assert!(kp.set_option(a, "port=rs485", true, &["port=mbus".into()]));
        assert!(kp.set_option(a, "port=mbus", true, &["port=rs485".into()]));
        assert_eq!(kp.options_of(a), ["stoermeldung", "port=mbus"]);
        let back: KProject = serde_json::from_str(&serde_json::to_string(&kp).unwrap()).unwrap();
        assert_eq!(back.options_of(a), kp.options_of(a));
        assert!(kp.set_option(a, "stoermeldung", false, &[]) && kp.set_option(a, "port=mbus", false, &[]));
        assert!(kp.device_options.is_empty(), "nothing left: no entry");
    }

    #[test]
    fn a_project_file_of_the_earlier_plc_shape_reads_as_the_record_and_is_saved_as_such() {
        let old = r#"{"version":1,"schema":"x.ewf","attributes":[],"plc":{"stations":[{"id":1,"tag":"-A1","family":"saia.pcd2","head":"PCD2.M4560","bus_addr":5,
            "modules":[{"slot":2,"typ":"PCD2.W340","settings":{"term":"on"},"sym":9}],"uses":[{"slot":2,"channel":"E1","dp":"a","signal":"Pt1000"}]}]}}"#;
        let kp: KProject = serde_json::from_str(old).expect("the earlier shape reads");
        assert_eq!(kp.plc.stations.len(), 1);
        assert_eq!((kp.plc.stations[0].bus_addr, kp.plc.cards.len(), kp.plc.uses[0].signal), (Some(5), 1, Some(kxmodel::Signal::Pt1000)));
        let text = serde_json::to_string(&kp).unwrap();
        assert!(text.contains("\"cards\"") && !text.contains("\"family\""), "{text}");
        assert_eq!(serde_json::from_str::<KProject>(&text).unwrap().plc, kp.plc, "the new shape reads back the same");
        let none: KProject = serde_json::from_str(r#"{"version":1,"schema":"x","attributes":[]}"#).unwrap();
        assert!(none.plc.is_empty() && !serde_json::to_string(&none).unwrap().contains("plc"));
    }
}
