//! Documents of the project and their issue to the parties.

use crate::kinds::{Linked, ObjectId};
use crate::structure::join;
use crate::{Date, Id, Party, Plant, Schematic};
use kxmodel::SheetId;

choice! {
    DocumentKind {
        #[default]
        Sheet = "sheet", "Blatt";
        List = "list", "Liste";
        Report = "report", "Bericht";
        Other = "other", "Anderes";
    }
}

choice! {
    /// Release state of a document.
    Release {
        #[default]
        Draft = "draft", "Entwurf";
        Checked = "checked", "Geprüft";
        Released = "released", "Freigegeben";
    }
}

/// A document: a sheet of a schematic, a list, a report.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Document {
    /// document number, unique when set
    pub number: String,
    pub title: String,
    pub kind: DocumentKind,
    /// document kind class after IEC 61355 (`EFS`, `EPC`)
    pub dcc: String,
    pub schematic: Option<Id<Schematic>>,
    /// the sheet in that schematic
    pub sheet: Option<SheetId>,
    pub plant: Option<Id<Plant>>,
    /// current revision index
    pub revision: String,
    pub release: Release,
}

/// The document kind class (IEC 61355) a sheet suggests: a circuit diagram `EFS`, a table of contents `BAB`, a parts
/// list `EPC`; `list` is the kind of a list sheet (`inhalt`, `stueck` …). Empty when there is no usual one.
pub fn suggested_dcc(kind: kxmodel::SheetKind, list: Option<&str>) -> &'static str {
    match (kind, list) {
        (_, Some("inhalt")) => "BAB",
        (_, Some("stueck")) => "EPC",
        (kxmodel::SheetKind::Electrical, None) => "EFS",
        _ => "",
    }
}

impl Linked for Document {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.schematic.map(ObjectId::from).into_iter().collect();
        out.extend(self.plant.map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        join(&self.number, &self.title)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.number.is_empty()).then(|| self.number.clone())
    }
}

choice! {
    /// Why documents went out.
    IssuePurpose {
        Approval = "approval", "Zur Prüfung";
        #[default]
        Execution = "execution", "Zur Ausführung";
        AsBuilt = "as-built", "Revision (as built)";
        Information = "information", "Zur Kenntnis";
    }
}

/// A document in an issue, with the revision it had then.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct IssuedDoc {
    pub document: Id<Document>,
    /// the revision index at the moment of the issue
    pub revision: String,
}

/// Documents sent to a party.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Issue {
    pub date: Option<Date>,
    pub to: Id<Party>,
    pub purpose: IssuePurpose,
    pub items: Vec<IssuedDoc>,
}

impl Linked for Issue {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out = vec![ObjectId::from(self.to)];
        out.extend(self.items.iter().map(|d| ObjectId::from(d.document)));
        out
    }

    fn name(&self) -> String {
        match self.date {
            Some(d) => format!("{} {d}", self.purpose.label()),
            None => self.purpose.label().to_string(),
        }
    }
}
