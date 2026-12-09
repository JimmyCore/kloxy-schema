//! Sheet kind: electrical schematic or principle diagram.
//!
//! A principle diagram shows pipes and ducts with symbols that carry no tag. Wires, nets, the
//! connection check, wire lists and the terminal plan do not apply to it. Whether a sheet is one is
//! the person's choice (kept in the sidecar file, by page number) or, without a choice, estimated by
//! `Session::sheet_kind`: a page title with "Prinzip", else more symbols without a kind than
//! devices. The result is the same function for everybody: [`is_principle`].

use crate::project::sidecar::KProject;
use kxewf::session::listrows::TerminalOrder;
use kxewf::session::Session;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetKind {
    /// guessed from the page
    #[default]
    Auto,
    Electrical,
    Principle,
}

impl SheetKind {
    pub const ALL: [SheetKind; 3] = [SheetKind::Auto, SheetKind::Electrical, SheetKind::Principle];

    pub fn label(self) -> &'static str {
        match self {
            SheetKind::Auto => "Automatisch",
            SheetKind::Electrical => "Stromlaufplan",
            SheetKind::Principle => "Prinzipschema",
        }
    }
}

/// Is this page a principle diagram (the choice, else the guess)?
pub fn is_principle(s: &Session, page: i64) -> bool {
    s.is_principle_sheet(page)
}

/// The numbers of all principle pages that are loaded or chosen.
pub fn principle_pages(s: &Session) -> Vec<i64> {
    s.page_list().into_iter().map(|p| p.0).filter(|n| s.is_principle_sheet(*n)).collect()
}

/// What the person chose for a page (`Auto` if nothing).
pub fn choice(kp: &KProject, page: i64) -> SheetKind {
    kp.sheet_kinds.get(&page).copied().unwrap_or_default()
}

/// Copies the choices of the sidecar file into the session (done with every `KProject::apply`).
pub fn apply(kp: &KProject, s: &mut Session) {
    s.terminal_order = if kp.terminals_ewf_order { TerminalOrder::Ewf } else { TerminalOrder::Strip };
    s.sheet_kind_override = kp
        .sheet_kinds
        .iter()
        .filter_map(|(p, k)| match k {
            SheetKind::Auto => None,
            SheetKind::Electrical => Some((*p, kxmodel::SheetKind::Electrical)),
            SheetKind::Principle => Some((*p, kxmodel::SheetKind::Principle)),
        })
        .collect();
}

/// Sets the choice for a page, in the sidecar file and in the session. `Auto` removes it.
pub fn set_kind(kp: &mut KProject, s: &mut Session, page: i64, kind: SheetKind) {
    if kind == SheetKind::Auto {
        kp.sheet_kinds.remove(&page);
    } else {
        kp.sheet_kinds.insert(page, kind);
    }
    apply(kp, s);
}

#[cfg(test)]
#[path = "sheetkind_tests.rs"]
mod tests;
