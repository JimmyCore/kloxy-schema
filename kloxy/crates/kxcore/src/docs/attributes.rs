//! The attributes the company defines (`merkmale.json` in the company folder) and their values in the open project.
//! The project follows the company's attributes when it opens and whenever they change, like the address book; a value
//! is set as one undo step with the project file.

use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxproject::{parse_value, value_text, AttributeDef, AttributeOf, CompanyAttributes, Edit, Holder, ObjectId, ValueType};
use serde::Serialize;

/// An attribute of the company, for the window «Merkmale».
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AttributeRow {
    pub def: AttributeDef,
    /// German: what it holds (`Datum`, `Zahl in kW`)
    pub type_label: String,
    /// German: what it is set on (`Anlage`)
    pub of_label: &'static str,
    /// values the open project holds of it
    pub used: usize,
}

/// The company's attributes after a change, with what happened.
#[derive(Serialize, Clone, Debug, Default)]
pub struct AttributesOut {
    pub message: String,
    pub attributes: Vec<AttributeRow>,
    /// what an attribute can be set on: code and German name
    pub kinds: Vec<(AttributeOf, &'static str)>,
}

/// An attribute of the open project on one holder, with its value as text.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ValueRow {
    pub attribute: ObjectId,
    pub key: String,
    pub label: String,
    pub value_type: ValueType,
    pub type_label: String,
    pub required: bool,
    /// the value as the user reads and types it; empty when none
    pub text: String,
}

fn company_dir() -> std::path::PathBuf {
    crate::base::settings::company_dir()
}

impl Workspace {
    /// The attributes of the company, the project first, then by kind and label.
    pub fn company_attributes(&self) -> Result<AttributesOut, String> {
        Ok(self.attributes_out(CompanyAttributes::load(&company_dir())?, String::new()))
    }

    /// Adds an attribute (`old` none) or changes one; the open project follows at once.
    pub fn company_attribute_set(&mut self, old: Option<(AttributeOf, String)>, def: AttributeDef) -> Result<AttributesOut, String> {
        let dir = company_dir();
        let mut c = CompanyAttributes::load(&dir)?;
        let label = def.label.clone();
        c.set(old.as_ref().map(|(of, k)| (*of, k.as_str())), def)?;
        c.save(&dir)?;
        let message = format!("Merkmal «{label}» gespeichert. {}", self.follow_attributes(&c)).trim().to_string();
        Ok(self.attributes_out(c, message))
    }

    /// Removes an attribute of the company; projects that have it keep it with their values.
    pub fn company_attribute_remove(&mut self, of: AttributeOf, key: &str) -> Result<AttributesOut, String> {
        let dir = company_dir();
        let mut c = CompanyAttributes::load(&dir)?;
        let label = c.find(of, key).map(|a| a.label.clone()).ok_or_else(|| format!("Das Merkmal {key} gibt es nicht mehr."))?;
        c.remove(of, key);
        c.save(&dir)?;
        Ok(self.attributes_out(c, format!("Merkmal «{label}» entfernt; Projekte, die es haben, behalten es mit ihren Werten.")))
    }

    fn attributes_out(&self, c: CompanyAttributes, message: String) -> AttributesOut {
        let project = self.doc.project.as_ref().map(|l| &l.project);
        let used = |d: &AttributeDef| {
            let Some(p) = project else { return 0 };
            let Some((id, _)) = p.objects().attributes.iter().find(|(_, a)| a.applies_to == d.applies_to && a.key == d.key) else { return 0 };
            p.values().filter(|(_, a, _)| *a == id).count()
        };
        let mut attributes: Vec<AttributeRow> = c.attributes.iter().map(|d| AttributeRow { type_label: d.value_type.label(), of_label: d.applies_to.label(), used: used(d), def: d.clone() }).collect();
        attributes.sort_by(|a, b| (a.def.applies_to != AttributeOf::Project, a.of_label, &a.def.label).cmp(&(b.def.applies_to != AttributeOf::Project, b.of_label, &b.def.label)));
        let kinds = AttributeOf::all().into_iter().filter(|k| *k != AttributeOf::Objects(kxproject::ObjectKind::AttributeDef)).map(|k| (k, k.label())).collect();
        AttributesOut { message, attributes, kinds }
    }

    /// Brings the open project up to the company's attributes and saves it; no undo step (the company is the source).
    /// A sentence for the message, empty when nothing changed.
    fn follow_attributes(&mut self, c: &CompanyAttributes) -> String {
        let Some(link) = self.doc.project.as_mut() else { return String::new() };
        let mut project = link.project.clone();
        let (done, deltas) = c.follow(&mut project);
        if deltas.is_empty() {
            return done.message();
        }
        match project.save(&link.file) {
            Err(e) => format!("Die Projektdatei konnte nicht gespeichert werden: {e}"),
            Ok(()) => {
                link.project = project;
                done.message()
            }
        }
    }

    /// When the schematic opens in its project: the project takes the company's attributes. A sentence, or empty.
    pub(crate) fn project_follow_attributes(&mut self) -> String {
        if self.doc.project.is_none() {
            return String::new();
        }
        match CompanyAttributes::load(&company_dir()) {
            Ok(c) => self.follow_attributes(&c),
            Err(e) => e,
        }
    }

    /// The attributes of the open project that `holder` can hold, with its values.
    pub fn attribute_values(&self, holder: Holder) -> Vec<ValueRow> {
        let Some(p) = self.doc.project.as_ref().map(|l| &l.project) else { return Vec::new() };
        let mut rows: Vec<ValueRow> = p
            .objects()
            .attributes
            .iter()
            .filter(|(_, a)| a.applies_to.holds(holder))
            .map(|(id, a)| ValueRow {
                attribute: id.into(),
                key: a.key.clone(),
                label: a.label.clone(),
                value_type: a.value_type.clone(),
                type_label: a.value_type.label(),
                required: a.required,
                text: p.value(holder, id).map(|v| value_text(v, p)).unwrap_or_default(),
            })
            .collect();
        rows.sort_by(|a, b| a.label.cmp(&b.label));
        rows
    }

    /// Sets the value of an attribute on `holder` from what the user typed; an empty text clears it. One undo step.
    pub fn attribute_value_set(&mut self, holder: Holder, attribute: ObjectId, text: &str) -> CommandOut {
        let ObjectId::AttributeDef(id) = attribute else { return out(self, false, "Das ist kein Merkmal.", vec![]) };
        self.project_change(|p| {
            let def = p.objects().attributes.get(id).cloned().ok_or("Das Merkmal steht nicht mehr im Projekt.")?;
            let value = parse_value(&def.value_type, text, p)?;
            if p.value(holder, id) == value.as_ref() {
                return Ok((Vec::new(), String::new()));
            }
            let a = p.apply(&Edit::SetValue { on: holder, attribute: id, value }).map_err(|e| e.to_string())?;
            Ok((vec![a.delta], format!("{} von {}: «{}».", def.label, p.holder_label(holder), text.trim())))
        })
    }
}
