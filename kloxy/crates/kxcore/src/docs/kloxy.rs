//! The command `file.tokloxy`: the open EWF project as a kloxy schematic (`.kxs` folder) next to it, with a report of
//! what could not be carried over.

use crate::out::{no, ok, CommandOut};
use crate::workspace::Workspace;
use std::path::{Path, PathBuf};

/// Where the kloxy schematic of an EWF project goes: next to it, `.ewf` replaced by `.kxs`.
pub fn target(ewf: &Path) -> PathBuf {
    ewf.with_extension("kxs")
}

/// Converts the open project, unsaved changes included, and gives the new folder with the report; an existing `.kxs`
/// is never overwritten.
pub fn convert(w: &mut Workspace) -> Result<(PathBuf, String), String> {
    let (s, kp) = (w.doc.session.as_mut().ok_or("Kein Schema geöffnet.")?, w.doc.kp.as_ref());
    let dir = s.project().map(|p| p.dir.clone()).ok_or("Nur ganze Projekte lassen sich umwandeln, kein einzelnes Blatt.")?;
    let to = target(&dir);
    let r = kxadapter::ewf::write_kxs_with(s, kp, &to)?;
    let mut msg = format!("In kloxy umgewandelt: {} Blätter, {} Geräte, {} Symbole, {} Potentiale → {}", r.sheets, r.devices, r.symbols, r.potentials, to.display());
    for n in &r.notes {
        msg.push('\n');
        msg.push_str(n);
    }
    Ok((to, msg))
}

/// `file.tokloxy`: [`convert`] as a command; the open project stays open. A KXS schema (also the twin of an EWF project)
/// is one already.
pub fn to_kloxy(w: &mut Workspace) -> CommandOut {
    if w.doc.kloxy.is_some() {
        return no(w, "Das ist schon ein KXS-Schema.");
    }
    match convert(w) {
        Ok((_, msg)) => ok(w, msg, vec![]),
        Err(e) => no(w, e),
    }
}
