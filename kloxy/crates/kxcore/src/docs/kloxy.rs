//! The command `file.tokloxy`: every project opens as a kloxy schematic, so there is nothing left to convert.

use crate::out::{no, CommandOut};
use crate::workspace::Workspace;

/// `file.tokloxy`: a KXS schema (also the twin of an EWF project) is one already.
pub fn to_kloxy(w: &mut Workspace) -> CommandOut {
    if w.doc.kloxy.is_some() {
        no(w, "Das ist schon ein KXS-Schema.")
    } else {
        no(w, "Kein Schema geöffnet.")
    }
}
