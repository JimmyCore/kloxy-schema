//! Principle diagram: reconciliation of plant model, catalog and schematic.

pub mod recon;

/// What a step on the plant model touched in the schematic.
#[derive(Clone, Debug, PartialEq)]
pub enum Touch {
    Nothing,
    All,
    Pages(Vec<i64>),
}

/// Error of a step. `dirty`: the schematic may already be touched (roll back); else nothing happened and the undo
/// point is simply dropped. `String` and `&str` count as "nothing happened".
#[derive(Clone, Debug, PartialEq)]
pub struct Fail {
    pub msg: String,
    pub dirty: bool,
}

impl From<String> for Fail {
    fn from(msg: String) -> Fail {
        Fail { msg, dirty: false }
    }
}

impl From<&str> for Fail {
    fn from(msg: &str) -> Fail {
        Fail { msg: msg.to_string(), dirty: false }
    }
}

/// An error after the schematic may have changed: the caller rolls back.
pub fn dirty(msg: impl Into<String>) -> Fail {
    Fail { msg: msg.into(), dirty: true }
}

/// Result of a step on the plant model: message and what it touched.
pub type Step = Result<(String, Touch), Fail>;
