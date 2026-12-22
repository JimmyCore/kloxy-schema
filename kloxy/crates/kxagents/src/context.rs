//! What a task's next request carries beside the conversation: the target plant, the company rules, what is still
//! open with what proves the placed items, and what changed since the task's last request. Built from the difference
//! of two revisions: what the model has seen and did not change is not sent again.

use crate::answer::Revision;
use kxmodel::{Sheet, SheetId};
use std::collections::HashMap;
use std::sync::Arc;

/// What the last request of a task carried: the next one sends only what differs.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub revision: Revision,
    /// the models of the sheets the request was built on, to name what changed on them since
    pub sheets: HashMap<SheetId, Arc<Sheet>>,
    pub plant: String,
    /// the outstanding items as sent
    pub open: Vec<String>,
}

/// One part of the context.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// the plant the task works on
    Plant(String),
    /// the company standard the project is checked against
    Rules(String),
    /// the company catalogue changed since the last request
    Catalog,
    /// requested items still to be placed
    Outstanding(Vec<String>),
    /// what proves the placed items, and the sources the task cited
    Evidence(Vec<String>),
    /// the state of a sheet (rails, free paths, strips)
    Sheet { page: i64, state: String },
    /// what changed on a sheet since the last request
    Changed { page: i64, lines: Vec<String> },
    /// sheets of the task that did not change since the last request
    Unchanged(Vec<i64>),
    /// Additional pages require an explicit, scoped read.
    Omitted(usize),
}

/// The context of the next request and the revision it was read from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub revision: Revision,
    pub parts: Vec<Part>,
}

impl Context {
    /// The text that goes in front of the user's message.
    pub fn render(&self) -> String {
        let pages = |v: &[i64]| v.iter().map(i64::to_string).collect::<Vec<_>>().join(", ");
        self.parts
            .iter()
            .map(|p| match p {
                Part::Plant(s) => format!(" Anlage: {s}."),
                Part::Rules(s) => format!(" Firmenstandard: {s}."),
                Part::Catalog => " Der Firmenkatalog hat sich seit deiner letzten Nachricht geändert: Artikel neu suchen, bevor du sie bindest.".to_string(),
                Part::Outstanding(v) => format!("\n[Offen] {}", v.join("; ")),
                Part::Evidence(v) => format!("\n[Belege] {}", v.join("; ")),
                Part::Sheet { state, .. } => state.clone(),
                Part::Changed { page, lines } => format!("\n[Geändert seit deiner letzten Nachricht] Blatt {page}: {}", lines.join("; ")),
                Part::Omitted(count) => format!("\n[Ausgelassen] {count} weitere Blätter. Bei Bedarf einzeln mit get_page lesen."),
                Part::Unchanged(v) => format!("\n[Unverändert seit deiner letzten Nachricht] Blatt {}.", pages(v)),
            })
            .collect()
    }

    /// Size of the text in bytes.
    pub fn bytes(&self) -> usize {
        self.render().len()
    }

    /// Rough number of tokens (four bytes each), for comparing requests.
    pub fn tokens(&self) -> usize {
        self.bytes().div_ceil(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_render_in_their_order() {
        let c = Context {
            revision: Revision::default(),
            parts: vec![
                Part::Plant("=L01 Lüftung".into()),
                Part::Changed { page: 104, lines: vec!["„a“ → „b“".into()] },
                Part::Unchanged(vec![102, 103]),
                Part::Outstanding(vec!["Pumpe 3~ #2: kein Platz".into()]),
            ],
        };
        let t = c.render();
        assert_eq!(
            t,
            " Anlage: =L01 Lüftung.\n[Geändert seit deiner letzten Nachricht] Blatt 104: „a“ → „b“\n[Unverändert seit deiner letzten Nachricht] Blatt 102, 103.\n[Offen] Pumpe 3~ #2: kein Platz"
        );
        assert_eq!(c.tokens(), t.len().div_ceil(4));
    }
}
