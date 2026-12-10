//! Attributes a company defines on an object kind (`Garantie bis` on plants). Their values belong to the object.

use crate::kinds::{Linked, ObjectId, ObjectKind};
use crate::ValueType;

/// The definition of an attribute.
#[derive(Clone, Debug, PartialEq)]
pub struct AttributeDef {
    /// stable key (`warranty_until`), unique per object kind
    pub key: String,
    /// German label for the UI
    pub label: String,
    pub applies_to: ObjectKind,
    pub value_type: ValueType,
    /// reported as missing where empty; never blocks entering data
    pub required: bool,
}

impl Default for AttributeDef {
    fn default() -> Self {
        AttributeDef { key: String::new(), label: String::new(), applies_to: ObjectKind::Plant, value_type: ValueType::Text, required: false }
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
        (!self.key.is_empty()).then(|| format!("{:?} {}", self.applies_to, self.key))
    }
}
