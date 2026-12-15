//! Setting a value from list rows into the devices they point at.

use super::data::sym_page;
use super::kinds::NOT_A_PROJECT;
use crate::articles::{apply_type, ArtPaths};
use kxewf::session::Session;
use kxmodel::edit::{Edit, Store};
use kxmodel::{ElementId, Field, PlacementId};
use serde::{Deserialize, Serialize};

/// What can be edited in a column.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ListField {
    /// article type (`sTyp`, bill of materials)
    Typ,
    /// description (`sBez`)
    Bezeichnung,
    /// terminal number (connection of the terminal)
    Klemme,
    // values of the cable's own record (kloxy projects): text, number of cores, cross-section, shield, outer
    // diameter, ends, length, laying, purpose
    CableText,
    CableCores,
    CableCrossSection,
    CableShielded,
    CableDiameter,
    CableFrom,
    CableTo,
    CableLength,
    CableLaying,
    CablePurpose,
    /// the cable core of a connection (kloxy projects)
    Core,
    // values of an object of the project file: a project article, a data point
    Quantity,
    Unit,
    Text,
    Purpose,
    Signal,
    AlarmClass,
    Bacnet,
    BacnetInstance,
    /// the plant of a project article or data point, by its code
    Plant,
    /// the cabinet of a project article, by its name or place
    Cabinet,
    // the key of a data point: its aggregate, function and code (function letter and number, `S01`)
    Aggregate,
    Function,
    PointCode,
}

/// The fields of an object of the project file a list writes, with their key in the catalog.
const PROJECT_KEYS: [(ListField, &str); 13] = [
    (ListField::Quantity, "quantity"),
    (ListField::Unit, "unit"),
    (ListField::Text, "text"),
    (ListField::Purpose, "purpose"),
    (ListField::Signal, "signal"),
    (ListField::AlarmClass, "alarm_class"),
    (ListField::Bacnet, "bacnet"),
    (ListField::BacnetInstance, "bacnet_instance"),
    (ListField::Plant, "plant"),
    (ListField::Cabinet, "cabinet"),
    (ListField::Aggregate, "aggregate"),
    (ListField::Function, "function"),
    (ListField::PointCode, "code"),
];

/// The fields of the cable's record with the key of their cable field.
const CABLE_KEYS: [(ListField, &str); 10] = [
    (ListField::CableText, "text"),
    (ListField::CableCores, "cores"),
    (ListField::CableCrossSection, "cross_section_mm2"),
    (ListField::CableShielded, "shielded"),
    (ListField::CableDiameter, "outer_diameter_mm"),
    (ListField::CableFrom, "from"),
    (ListField::CableTo, "to"),
    (ListField::CableLength, "length_m"),
    (ListField::CableLaying, "laying"),
    (ListField::CablePurpose, "purpose"),
];

impl ListField {
    pub fn label(self) -> &'static str {
        match self {
            ListField::Typ => "Artikel",
            ListField::Bezeichnung => "Bezeichnung",
            ListField::Klemme => "Klemmennummer",
            ListField::CableText => "Kabeltext",
            ListField::CableCores => "Anzahl Adern",
            ListField::CableCrossSection => "Querschnitt",
            ListField::CableShielded => "Geschirmt",
            ListField::CableDiameter => "Aussendurchmesser",
            ListField::CableFrom => "Von",
            ListField::CableTo => "Nach",
            ListField::CableLength => "Länge",
            ListField::CableLaying => "Verlegeart",
            ListField::CablePurpose => "Verwendung",
            ListField::Core => "Ader",
            ListField::Quantity => "Menge",
            ListField::Unit => "Einheit",
            ListField::Text => "Text",
            ListField::Purpose => "Zweck",
            ListField::Signal => "Signal",
            ListField::AlarmClass => "Alarmklasse",
            ListField::Bacnet => "BACnet-Objekt",
            ListField::BacnetInstance => "BACnet-Instanz",
            ListField::Plant => "Anlage",
            ListField::Cabinet => "Schrank",
            ListField::Aggregate => "Aggregat",
            ListField::Function => "Funktion",
            ListField::PointCode => "Datenpunkt",
        }
    }

    /// Written only in kloxy projects: EWF keeps a cable's data at its symbol and shows a core by its symbol.
    pub fn kloxy_only(self) -> bool {
        self.cable_key().is_some() || self == ListField::Core
    }

    /// The cable field this column writes in the cable's record; none for the fields on the sheet.
    pub fn cable_key(self) -> Option<&'static str> {
        CABLE_KEYS.iter().find(|(f, _)| *f == self).map(|(_, k)| *k)
    }

    /// The field of an object of the project file this column writes (`quantity`); the article too.
    pub fn project_key(self) -> Option<&'static str> {
        match self {
            ListField::Typ => Some("article"),
            f => PROJECT_KEYS.iter().find(|(x, _)| *x == f).map(|(_, k)| *k),
        }
    }

    /// The column of the field `key` of an object of the project file.
    pub fn of_project_key(key: &str) -> Option<ListField> {
        PROJECT_KEYS.iter().find(|(_, k)| *k == key).map(|(f, _)| *f)
    }

    /// The column of the cable field `key` of the record.
    pub fn of_cable_key(key: &str) -> Option<ListField> {
        CABLE_KEYS.iter().find(|(_, k)| *k == key).map(|(f, _)| *f)
    }
}

/// What setting a value in list rows will touch: per device its sheet, the first object of its group and the object
/// carrying the field.
#[derive(Clone, Debug)]
pub struct SetPlan {
    pub field: ListField,
    pub todo: Vec<(PlacementId, i64, ElementId, Option<ElementId>)>,
    /// devices without this field
    pub missing: usize,
}

/// Plans setting `value` in the rows of the devices `syms`; changes nothing.
pub fn plan_set(s: &Session, field: ListField, syms: &[PlacementId], value: &str) -> Result<SetPlan, String> {
    if s.project().is_none() {
        return Err(NOT_A_PROJECT.into());
    }
    if field.cable_key().is_some() {
        return Err(kxewf::session::store::EWF_CABLES.into());
    }
    if field == ListField::Core {
        return Err(kxewf::session::store::EWF_CORES.into());
    }
    if field == ListField::Klemme && value.trim().is_empty() {
        return Err("Eine Klemmennummer darf nicht leer sein.".into());
    }
    let devs = s.devices();
    let mut todo = Vec::new();
    let mut missing = 0usize;
    for &id in syms {
        let page = sym_page(&devs, id);
        let Some(d) = s.model(page).and_then(|m| m.devices.iter().find(|d| d.placement == Some(id)).cloned()) else {
            missing += 1;
            continue;
        };
        let target = match field {
            ListField::Typ => d.text(&Field::Type).map(|t| t.id),
            ListField::Bezeichnung => d.text(&Field::Desc).map(|t| t.id),
            ListField::Klemme => d.pins.first().map(|p| p.id),
            _ => None,
        };
        // without a terminal number there is nothing to set; a missing description gets its field (below)
        if target.is_none() && field == ListField::Klemme {
            missing += 1;
            continue;
        }
        todo.push((id, page, d.id, target));
    }
    if todo.is_empty() {
        return Err(format!("{}: kein Gerät mit diesem Feld gefunden.", field.label()));
    }
    Ok(SetPlan { field, todo, missing })
}

/// One cell to set from a list: the field of its column, the devices of its row, the new value.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CellSet {
    pub field: ListField,
    pub syms: Vec<PlacementId>,
    pub value: String,
    /// the cable or device of the row; a cable without a symbol is written through it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<kxmodel::TagId>,
    /// the wire pieces of a connection and their sheet; the core of a connection is written through them
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wires: Vec<kxmodel::ElementId>,
    /// the objects of the project file the row shows; their fields are written in the project file
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<kxproject::ObjectId>,
    #[serde(default)]
    pub page: i64,
}

/// A cell that cannot be set: its place among the cells asked for and why, in one line.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CellRefusal {
    pub index: usize,
    pub reason: String,
}

/// Plans all cells; changes nothing. Returns the plans of the cells that can be set (with their index) and the
/// refusals of the others.
pub fn plan_cells(s: &Session, cells: &[CellSet]) -> (Vec<(usize, SetPlan)>, Vec<CellRefusal>) {
    let mut plans = Vec::new();
    let mut refused = Vec::new();
    for (index, c) in cells.iter().enumerate() {
        match plan_set(s, c.field, &c.syms, &c.value) {
            Ok(p) => plans.push((index, p)),
            Err(reason) => refused.push(CellRefusal { index, reason }),
        }
    }
    (plans, refused)
}

/// Sets planned cells as the properties on the sheet would, then the list sheets follow once. Returns the message.
pub fn apply_cells(s: &mut Session, plans: &[(&SetPlan, &str)], src: &ArtPaths) -> String {
    let mut failed = 0usize;
    for (plan, value) in plans {
        failed += apply_plan(s, plan, value, src);
    }
    let _ = s.refresh_lists();
    let failed = if failed > 0 { format!(" {failed} liessen sich nicht setzen.") } else { String::new() };
    match plans {
        [(plan, value)] => {
            let skipped = if plan.missing > 0 { format!(" {} ohne dieses Feld übersprungen.", plan.missing) } else { String::new() };
            format!("{} bei {} {} auf „{}“ gesetzt.{skipped}{failed}", plan.field.label(), plan.todo.len(), if plan.todo.len() == 1 { "Objekt" } else { "Objekten" }, value.trim())
        }
        _ => {
            let devices: std::collections::HashSet<PlacementId> = plans.iter().flat_map(|(p, _)| p.todo.iter().map(|t| t.0)).collect();
            format!("{} Zellen gesetzt, {} Geräte.{failed}", plans.len(), devices.len())
        }
    }
}

/// Sets the value as the properties on the sheet would, then the list sheets follow. Returns the message.
pub fn apply_set(s: &mut Session, plan: &SetPlan, value: &str, src: &ArtPaths) -> String {
    apply_cells(s, &[(plan, value)], src)
}

/// Sets one planned value in its devices; returns how many could not be set.
fn apply_plan(s: &mut Session, plan: &SetPlan, value: &str, src: &ArtPaths) -> usize {
    let value = value.trim();
    let mut failed = 0usize;
    for (id, page, first, target) in &plan.todo {
        match (plan.field, target) {
            // the type as in the field „Artikel“ of the properties (also without a visible type field)
            (ListField::Typ, _) => {
                let _ = apply_type(s, *page, *first, value, src);
            }
            // description and terminal number as a text on the sheet (the terminal number goes into the project data)
            (field, Some(obj)) => {
                let set = s.sheet_id(*page).map(|sheet| match field {
                    ListField::Klemme => Edit::SetPinName { sheet, pin: *obj, name: value.to_string() },
                    _ => Edit::SetDeviceText { sheet, device: *obj, field: Field::Desc, text: value.to_string() },
                });
                if set.is_none_or(|e| s.apply(&e).is_err()) {
                    failed += 1;
                }
            }
            // the symbol has no field „Bezeichnung“: add one below the tag
            (ListField::Bezeichnung, None) if !value.is_empty() => {
                s.add_device_field(*id, &Field::Desc, value);
            }
            (_, None) => {}
        }
    }
    failed
}
