//! Attributes a company defines on the project or on an object kind (`Garantie bis` on plants). Their values belong to
//! the project or the object that holds them.

use crate::edit::Holder;
use crate::kinds::{Linked, ObjectId, ObjectKind};
use crate::ValueType;

/// What an attribute is set on: the project itself or every object of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AttributeOf {
    Project,
    Objects(ObjectKind),
}

impl AttributeOf {
    /// Stable key for files and the SDK: `project` or the code of the kind.
    pub fn code(self) -> &'static str {
        match self {
            AttributeOf::Project => "project",
            AttributeOf::Objects(k) => k.code(),
        }
    }

    pub fn from_code(code: &str) -> Option<AttributeOf> {
        if code == "project" {
            return Some(AttributeOf::Project);
        }
        ObjectKind::ALL.iter().copied().find(|k| k.code() == code).map(AttributeOf::Objects)
    }

    /// German, for the UI.
    pub fn label(self) -> &'static str {
        match self {
            AttributeOf::Project => "Projekt",
            AttributeOf::Objects(k) => k.label(),
        }
    }

    /// Every choice, the project first.
    pub fn all() -> Vec<AttributeOf> {
        std::iter::once(AttributeOf::Project).chain(ObjectKind::ALL.iter().copied().map(AttributeOf::Objects)).collect()
    }

    /// May `holder` hold a value of an attribute set on this?
    pub fn holds(self, holder: Holder) -> bool {
        match (self, holder) {
            (AttributeOf::Project, Holder::Project) => true,
            (AttributeOf::Objects(k), Holder::Object(o)) => o.kind() == k,
            _ => false,
        }
    }
}

crate::id::by_code!(AttributeOf, "eine Art von Objekt oder «project»");

impl From<ObjectKind> for AttributeOf {
    fn from(k: ObjectKind) -> AttributeOf {
        AttributeOf::Objects(k)
    }
}

/// The definition of an attribute.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AttributeDef {
    /// stable key (`warranty_until`), unique per object kind
    pub key: String,
    /// German label for the UI
    pub label: String,
    pub applies_to: AttributeOf,
    pub value_type: ValueType,
    /// reported as missing where empty; never blocks entering data
    pub required: bool,
}

impl Default for AttributeDef {
    fn default() -> Self {
        AttributeDef { key: String::new(), label: String::new(), applies_to: AttributeOf::Objects(ObjectKind::Plant), value_type: ValueType::Text, required: false }
    }
}

impl Linked for AttributeDef {
    fn refs(&self) -> Vec<ObjectId> {
        Vec::new()
    }

    fn name(&self) -> String {
        if self.label.is_empty() {
            self.key.clone()
        } else {
            self.label.clone()
        }
    }

    fn unique_key(&self) -> Option<String> {
        (!self.key.is_empty()).then(|| format!("{} {}", self.applies_to.code(), self.key))
    }
}
