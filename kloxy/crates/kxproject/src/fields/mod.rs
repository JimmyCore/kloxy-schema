//! The field catalog: every field of the project and of the schematic model, with its type, unit, whether and how it
//! is written, and the relations between subjects. Lists, title blocks, offers, filters, exports and the SDK read
//! fields only through paths of this catalog (`terminal.cable.tag`, `plant.cabinet.location.code`).
//!
//! The catalog describes; it holds no values. The readers next to it ([`project`], [`model`]) give the values of
//! stored fields and take every field of their types apart, so a new field does not compile until it has a key, and
//! the tests check that every key has an entry here.

mod master;
mod model;
pub mod project;

pub use model::{cable_values, channel_values, class_code, conductor_values, device_text_key, device_values, potential_values, role_code, set_cable_value, terminal_kind_code};

use crate::ObjectKind;
use kxmodel::Field;
use std::sync::OnceLock;

/// What a field belongs to: the project head, a project object, a part of one, or an object of the schematic model or
/// the master data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Subject {
    Head,
    Object(ObjectKind),
    /// a position of an offer
    OfferPosition,
    /// a document in an issue
    IssuedDoc,
    Sheet,
    /// a function or aggregate named over a path of a sheet
    SheetFunction,
    Device,
    Pin,
    Terminal,
    Cable,
    Core,
    Conductor,
    Potential,
    /// a PLC channel
    Channel,
    DataPoint,
    /// an article of the article master
    Article,
}

impl Subject {
    /// Every subject, project first.
    pub fn all() -> Vec<Subject> {
        let mut out = vec![Subject::Head];
        // data points of the project file are records of the data point subject, next to the drawn ones
        out.extend(ObjectKind::ALL.iter().filter(|k| **k != ObjectKind::DataPoint).map(|k| Subject::Object(*k)));
        out.extend([
            Subject::OfferPosition,
            Subject::IssuedDoc,
            Subject::Sheet,
            Subject::SheetFunction,
            Subject::Device,
            Subject::Pin,
            Subject::Terminal,
            Subject::Cable,
            Subject::Core,
            Subject::Conductor,
            Subject::Potential,
            Subject::Channel,
            Subject::DataPoint,
            Subject::Article,
        ]);
        out
    }

    /// Stable key, the first segment of an absolute path.
    pub fn key(self) -> &'static str {
        match self {
            Subject::Head => "project",
            Subject::Object(k) => k.code(),
            Subject::OfferPosition => "offer_position",
            Subject::IssuedDoc => "issued_doc",
            Subject::Sheet => "sheet",
            Subject::SheetFunction => "sheet_function",
            Subject::Device => "device",
            Subject::Pin => "pin",
            Subject::Terminal => "terminal",
            Subject::Cable => "cable",
            Subject::Core => "core",
            Subject::Conductor => "conductor",
            Subject::Potential => "potential",
            Subject::Channel => "channel",
            Subject::DataPoint => "data_point",
            Subject::Article => "article",
        }
    }

    /// German, for the UI.
    pub fn label(self) -> &'static str {
        match self {
            Subject::Head => "Projekt",
            Subject::Object(k) => k.label(),
            Subject::OfferPosition => "Offertposition",
            Subject::IssuedDoc => "Versandtes Dokument",
            Subject::Sheet => "Blatt",
            Subject::SheetFunction => "Funktion im Pfad",
            Subject::Device => "Gerät",
            Subject::Pin => "Anschluss",
            Subject::Terminal => "Klemme",
            Subject::Cable => "Kabel",
            Subject::Core => "Ader",
            Subject::Conductor => "Leiter",
            Subject::Potential => "Potential",
            Subject::Channel => "SPS-Kanal",
            Subject::DataPoint => "Datenpunkt",
            Subject::Article => "Artikel",
        }
    }

    pub fn from_key(key: &str) -> Option<Subject> {
        Subject::all().into_iter().find(|s| s.key() == key)
    }
}

/// The type of a field's value.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldType {
    Text,
    /// a number in `unit` (empty: without unit)
    Number {
        unit: &'static str,
    },
    Integer,
    Bool,
    Date,
    Money,
    Rate,
    /// one of the codes, each with its German label
    Choice(Vec<(&'static str, &'static str)>),
}

/// What writes a schematic field: one of the operations of `kxmodel::edit::Edit`.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelWrite {
    /// `Edit::SetArticle`
    Article,
    /// `Edit::SetDeviceText` with this field
    DeviceText(Field),
    /// `Edit::SetNumberedText` with this number
    NumberedText(u8),
    /// `Edit::SetPinName`
    PinName,
    /// `RegisterEdit::SetCable`: a value of the cable's own record, kept by kloxy projects only
    Register,
    /// `Edit::SetCore`: the cable core of a conductor, kept by kloxy projects only
    Core,
}

/// Whether and how a field is written.
#[derive(Clone, Debug, PartialEq)]
pub enum Access {
    /// by the project operation on its owner (`Edit::Set`, for the head `Edit::SetHead`)
    Project,
    /// by a schematic operation
    Model(ModelWrite),
    /// on the sheet only, never in a table (tags)
    SheetOnly,
    /// kept by the schematic format; no operation writes it yet
    Stored,
    /// master data, edited in its library
    Master,
    /// follows from other data; read-only
    Derived,
}

impl Access {
    /// Can a table write this field?
    pub fn writable(&self) -> bool {
        matches!(self, Access::Project | Access::Model(_))
    }
}

/// A field of a subject.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldDef {
    pub subject: Subject,
    pub key: &'static str,
    pub label: &'static str,
    pub ty: FieldType,
    pub access: Access,
}

/// How a relation finds its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// by id
    Id,
    /// by code or number as text (a plant code on a sheet, an article number on a device)
    Code,
    /// the other side holds the reference
    Reverse,
    /// a part held inside the subject (the positions of an offer)
    Part,
}

/// A step from one subject to another (`terminal.cable`, `plant.cabinet`).
#[derive(Clone, Debug, PartialEq)]
pub struct Relation {
    pub subject: Subject,
    pub key: &'static str,
    pub label: &'static str,
    pub to: Subject,
    /// leads to several objects
    pub many: bool,
    pub link: Link,
    pub access: Access,
}

/// A path resolved in the catalog: the relations it follows and the field it ends on.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved<'a> {
    pub steps: Vec<&'a Relation>,
    pub field: &'a FieldDef,
}

impl Resolved<'_> {
    /// Does the path lead to several values (a step over a relation to many)?
    pub fn many(&self) -> bool {
        self.steps.iter().any(|r| r.many)
    }

    /// Can a table write the value in a row of the root subject? Only a field of the subject itself; a field of
    /// another object is written at that object.
    pub fn writable(&self) -> bool {
        self.steps.is_empty() && self.field.access.writable()
    }
}

/// Why a path does not resolve. The text is German.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathError {
    Empty,
    /// the segment is neither a field nor a relation of the subject
    Unknown {
        subject: Subject,
        segment: String,
    },
    /// the path ends on a relation, not on a field
    EndsOnRelation {
        subject: Subject,
        segment: String,
    },
    /// a field in the middle of the path
    FieldInside {
        subject: Subject,
        segment: String,
    },
}

impl std::fmt::Display for PathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PathError::Empty => f.write_str("Der Feldpfad ist leer."),
            PathError::Unknown { subject, segment } => write!(f, "«{segment}» gibt es bei {} nicht.", subject.label()),
            PathError::EndsOnRelation { subject, segment } => write!(f, "«{segment}» ist ein Verweis von {}; der Pfad muss bei einem Feld enden.", subject.label()),
            PathError::FieldInside { subject, segment } => write!(f, "«{segment}» ist ein Feld von {} und kein Verweis; danach kann nichts mehr folgen.", subject.label()),
        }
    }
}

impl std::error::Error for PathError {}

/// All fields and relations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    fields: Vec<FieldDef>,
    relations: Vec<Relation>,
}

impl Catalog {
    pub fn fields(&self) -> &[FieldDef] {
        &self.fields
    }

    pub fn relations(&self) -> &[Relation] {
        &self.relations
    }

    pub fn field(&self, subject: Subject, key: &str) -> Option<&FieldDef> {
        self.fields.iter().find(|f| f.subject == subject && f.key == key)
    }

    pub fn relation(&self, subject: Subject, key: &str) -> Option<&Relation> {
        self.relations.iter().find(|r| r.subject == subject && r.key == key)
    }

    pub fn fields_of(&self, subject: Subject) -> impl Iterator<Item = &FieldDef> {
        self.fields.iter().filter(move |f| f.subject == subject)
    }

    pub fn relations_of(&self, subject: Subject) -> impl Iterator<Item = &Relation> {
        self.relations.iter().filter(move |r| r.subject == subject)
    }

    /// Resolves `path` (`cable.tag`) starting at `root`.
    pub fn resolve(&self, root: Subject, path: &str) -> Result<Resolved<'_>, PathError> {
        let segments: Vec<&str> = path.split('.').map(str::trim).collect();
        if segments.iter().all(|s| s.is_empty()) {
            return Err(PathError::Empty);
        }
        let mut subject = root;
        let mut steps = Vec::new();
        for (i, seg) in segments.iter().enumerate() {
            let last = i + 1 == segments.len();
            if let Some(f) = self.field(subject, seg) {
                if !last {
                    return Err(PathError::FieldInside { subject, segment: seg.to_string() });
                }
                return Ok(Resolved { steps, field: f });
            }
            let Some(r) = self.relation(subject, seg) else {
                return Err(PathError::Unknown { subject, segment: seg.to_string() });
            };
            if last {
                return Err(PathError::EndsOnRelation { subject, segment: seg.to_string() });
            }
            steps.push(r);
            subject = r.to;
        }
        Err(PathError::Empty)
    }

    /// Resolves an absolute path whose first segment names the subject (`plant.cabinet.name`).
    pub fn resolve_absolute(&self, path: &str) -> Result<(Subject, Resolved<'_>), PathError> {
        let (head, rest) = path.split_once('.').ok_or(PathError::Empty)?;
        let subject = Subject::from_key(head.trim()).ok_or_else(|| PathError::Unknown { subject: Subject::Head, segment: head.trim().to_string() })?;
        Ok((subject, self.resolve(subject, rest)?))
    }
}

/// The catalog of this program version.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut c = Catalog::default();
        project::define(&mut c);
        model::define(&mut c);
        master::define(&mut c);
        c
    })
}

/// Adds the fields and relations of one subject.
pub(crate) struct Defs<'a> {
    catalog: &'a mut Catalog,
    subject: Subject,
}

impl<'a> Defs<'a> {
    pub(crate) fn of(catalog: &'a mut Catalog, subject: Subject) -> Defs<'a> {
        Defs { catalog, subject }
    }

    pub(crate) fn field(self, key: &'static str, label: &'static str, ty: FieldType, access: Access) -> Self {
        self.catalog.fields.push(FieldDef { subject: self.subject, key, label, ty, access });
        self
    }

    pub(crate) fn text(self, key: &'static str, label: &'static str, access: Access) -> Self {
        self.field(key, label, FieldType::Text, access)
    }

    pub(crate) fn one(self, key: &'static str, label: &'static str, to: Subject, link: Link, access: Access) -> Self {
        self.catalog.relations.push(Relation { subject: self.subject, key, label, to, many: false, link, access });
        self
    }

    pub(crate) fn many(self, key: &'static str, label: &'static str, to: Subject, link: Link, access: Access) -> Self {
        self.catalog.relations.push(Relation { subject: self.subject, key, label, to, many: true, link, access });
        self
    }
}

/// Number with a unit.
pub(crate) fn number(unit: &'static str) -> FieldType {
    FieldType::Number { unit }
}
