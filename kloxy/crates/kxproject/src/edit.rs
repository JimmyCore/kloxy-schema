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
    /// The value of a company attribute on an object; `None` clears it.
    SetValue {
        on: ObjectId,
        attribute: Id<AttributeDef>,
        value: Option<Value>,
    },
}

/// What an operation made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// the id of the new object of an [`Edit::Add`]
    pub new: Option<ObjectId>,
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
