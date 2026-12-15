//! Setting a value from list rows into the devices they point at.

use kxmodel::{ElementId, PlacementId};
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
