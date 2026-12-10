//! The command `file.tokloxy`: the open EWF project as a kloxy schematic (`.kxs` folder) next to it, with a report of
//! what could not be carried over.

use crate::out::{no, ok, CommandOut};
use crate::workspace::Workspace;
use std::path::{Path, PathBuf};

/// Where the kloxy schematic of an EWF project goes: next to it, `.ewf` replaced by `.kxs`.
pub fn target(ewf: &Path) -> PathBuf {
    ewf.with_extension("kxs")
}

/// `file.tokloxy`: converts the open project, unsaved changes included; an existing `.kxs` is never overwritten.
pub fn to_kloxy(w: &mut Workspace) -> CommandOut {
    let Some(s) = w.doc.session.as_mut() else { return no(w, "Kein Schema geöffnet.") };
    let Some(dir) = s.project().map(|p| p.dir.clone()) else { return no(w, "Nur ganze Projekte lassen sich umwandeln, kein einzelnes Blatt.") };
    let to = target(&dir);
    match kxsdk::convert::write_kxs(s, &to) {
        Ok(r) => {
            let mut msg = format!("In kloxy umgewandelt: {} Blätter, {} Geräte, {} Symbole, {} Potentiale → {}", r.sheets, r.devices, r.symbols, r.potentials, to.display());
            for n in &r.notes {
                msg.push('\n');
                msg.push_str(n);
            }
            ok(w, msg, vec![])
        }
        Err(e) => no(w, e),
    }
}
