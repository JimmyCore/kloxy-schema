//! Operations on the project and why one is refused.

use crate::kinds::{Object, ObjectId, ObjectKind};
use crate::{AttributeDef, Head, Id, Value};

/// One change of the project. Every change goes through [`crate::Project::apply`]: from the UI, a list, the AI or the
/// SDK.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// A new object; it gets the next id of its kind.
    Add(Object),
    /// Replaces the object `id` with one of the same kind.
    Set(ObjectId, Object),
    /// Deletes an object that nothing uses any more, with the attribute values it holds.
    Remove(ObjectId),
    SetHead(Head),
    /// The value of a company attribute on the project or an object; `None` clears it.
    SetValue {
        on: Holder,
        attribute: Id<AttributeDef>,
        value: Option<Value>,
    },
}

/// What an operation made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applied {
    /// the id of the new object of an [`Edit::Add`]
    pub new: Option<ObjectId>,
    /// what it changed, by id: for undo and the AI proposal
    pub delta: Delta,
}

/// What operations changed, by id: each object, the head and each attribute value before and after. Undone and done
/// again with [`crate::Project::revert`] and [`crate::Project::reapply`], which touch only what is still as this delta
/// left it, so changes made since by someone else stay.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delta {
    pub(crate) planning: crate::planning::Changes,
    pub(crate) objects: Vec<(ObjectId, Option<Object>, Option<Object>)>,
    pub(crate) head: Option<(Head, Head)>,
    pub(crate) values: Vec<(ValueKey, Option<Value>, Option<Value>)>,
}

/// Where an attribute value sits: its holder and its attribute.
pub(crate) type ValueKey = (Holder, Id<AttributeDef>);

impl Delta {
    pub fn is_empty(&self) -> bool {
        self.planning.is_empty() && self.objects.is_empty() && self.head.is_none() && self.values.is_empty()
    }

    /// The objects it touches, each once.
    pub fn touched(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.objects.iter().map(|(id, _, _)| *id).collect();
        out.sort();
        out.dedup();
        out
    }

    /// This delta followed by `next`, as one: per id the state before the first and after the last.
    pub fn then(mut self, next: Delta) -> Delta {
        for (id, before, after) in next.objects {
            match self.objects.iter_mut().find(|(i, _, _)| *i == id) {
                Some(slot) => slot.2 = after,
                None => self.objects.push((id, before, after)),
            }
        }
        for (id, (before, after)) in next.planning {
            self.planning.entry(id).or_insert_with(|| (before, None)).1 = after;
        }
        self.head = match (self.head, next.head) {
            (Some((a, _)), Some((_, b))) => Some((a, b)),
            (a, b) => a.or(b),
        };
        for (key, before, after) in next.values {
            match self.values.iter_mut().find(|(k, _, _)| *k == key) {
                Some(slot) => slot.2 = after,
                None => self.values.push((key, before, after)),
            }
        }
        self
    }
}

/// What [`crate::Project::revert`] or [`crate::Project::reapply`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merged {
    /// changes taken back or done again
    pub applied: usize,
    /// changes left as they are because they were changed since
    pub kept: usize,
}

/// What holds the value of an attribute: the project itself or one of its objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Holder {
    Project,
    Object(ObjectId),
}

impl Holder {
    pub fn object(self) -> Option<ObjectId> {
        match self {
            Holder::Project => None,
            Holder::Object(o) => Some(o),
        }
    }
}

impl Holder {
    /// `project` or the code of the object (`plant:3`), as in files.
    pub fn code(self) -> String {
        match self {
            Holder::Project => "project".into(),
            Holder::Object(o) => o.code(),
        }
    }

    pub fn from_code(code: &str) -> Option<Holder> {
        if code == "project" {
            return Some(Holder::Project);
        }
        ObjectId::from_code(code).map(Holder::Object)
    }
}

impl serde::Serialize for Holder {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.code())
    }
}

impl<'de> serde::Deserialize<'de> for Holder {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let code = <String as serde::Deserialize>::deserialize(d)?;
        Holder::from_code(&code).ok_or_else(|| serde::de::Error::custom(format!("«{code}» ist weder «project» noch eine Objekt-Id")))
    }
}

impl From<ObjectId> for Holder {
    fn from(o: ObjectId) -> Holder {
        Holder::Object(o)
    }
}

/// Something that refers to an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum User {
    Head,
    Object(ObjectId),
}

/// Why an operation was refused. The project is then as it was before. The texts are German, for user and AI.
#[derive(Clone, Debug, PartialEq)]
pub enum EditError {
    /// the object is not in the project
    Missing(ObjectId),
    /// the new object is of another kind than the one it should replace
    WrongKind { id: ObjectId, given: ObjectKind },
    /// the object is still used; `users` says by whom, with their names
    InUse { object: ObjectId, name: String, users: Vec<(User, String)> },
    /// `from` refers to an object that does not exist
    Dangling { from: String, to: ObjectId },
    /// the key of `name` is already taken by `existing`
    Duplicate { name: String, existing: String },
    /// a rule of the project, as a sentence
    Broken(String),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::Missing(id) => write!(f, "{} {} gibt es im Projekt nicht.", id.kind().label(), id.number()),
            EditError::WrongKind { id, given } => write!(f, "{} {} kann nicht durch ein Objekt der Art «{}» ersetzt werden.", id.kind().label(), id.number(), given.label()),
            EditError::InUse { name, users, .. } => {
                const SHOWN: usize = 5;
                let names: Vec<&str> = users.iter().take(SHOWN).map(|(_, n)| n.as_str()).collect();
                write!(f, "{name} wird noch verwendet: {}", names.join(", "))?;
                if users.len() > SHOWN {
                    write!(f, " und {} weitere", users.len() - SHOWN)?;
                }
                f.write_str(".")
            }
            EditError::Dangling { from, to } => write!(f, "{from} verweist auf {} {}, das es nicht gibt.", to.kind().label(), to.number()),
            EditError::Duplicate { name, existing } => write!(f, "{name} ist nicht eindeutig: {existing} hat denselben Schlüssel."),
            EditError::Broken(text) => f.write_str(text),
        }
    }
}

impl std::error::Error for EditError {}

impl From<EditError> for String {
    fn from(e: EditError) -> String {
        e.to_string()
    }
}
