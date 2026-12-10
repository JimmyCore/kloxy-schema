//! The command `file.tokloxy`: the open EWF project as a kloxy project (`.kxp` folder) next to it, with a report of
//! what could not be carried over.

use crate::out::{no, ok, CommandOut};
use crate::workspace::Workspace;
use std::path::{Path, PathBuf};

/// Where the kloxy project of an EWF project goes: next to it, `.ewf` replaced by `.kxp`.
pub fn target(ewf: &Path) -> PathBuf {
    ewf.with_extension("kxp")
}

/// `file.tokloxy`: converts the open project, unsaved changes included; an existing `.kxp` is never overwritten.
pub fn to_kloxy(w: &mut Workspace) -> CommandOut {
    let Some(s) = w.doc.session.as_mut() else { return no(w, "Kein Schema geöffnet.") };
    let Some(dir) = s.project().map(|p| p.dir.clone()) else { return no(w, "Nur ganze Projekte lassen sich umwandeln, kein einzelnes Blatt.") };
    let to = target(&dir);
    match kxsdk::convert::write_kxp(s, &to) {
        Ok(r) => {
            let mut msg = format!("In kloxy umgewandelt: {} Blätter, {} Geräte, {} Symbole, {} Potentiale → {}", r.sheets, r.devices, r.symbols, r.potentials, to.display());
            for n in &r.notes {
                msg.push_str("\n");
                msg.push_str(n);
            }
            ok(w, msg, vec![])
        }
        Err(e) => no(w, e),
    }
}
