//! Sheet kind: electrical schematic or principle diagram.
//!
//! A principle diagram shows pipes and ducts with symbols that carry no tag. Wires, nets, the
//! connection check, wire lists and the terminal plan do not apply to it. Whether a sheet is one is
//! the person's choice (kept in the sidecar file, by page number) or, without a choice, estimated by
//! `Session::sheet_kind`: a page title with "Prinzip", else more symbols without a kind than
//! devices. The result is the same function for everybody: [`is_principle`].

use crate::project::sidecar::KProject;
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

/// What the person chose for a page (`Auto` if nothing).
pub fn choice(kp: &KProject, page: i64) -> SheetKind {
    kp.sheet_kinds.get(&page).copied().unwrap_or_default()
}
