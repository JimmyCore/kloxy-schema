//! Settings of the project (`main.ewm` header): applying them in the workspace and the command.

use crate::base::args::parse_args;
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace, PROPOSAL_OPEN};
use kxdocs::project::{self as pd, ProjectSettings};

impl Workspace {
    /// Sets settings: pairs (key, value) as `kxdocs::project::plan_settings` checks them. The header record and the path
    /// rule change in one undo step, the tags follow the rule in the same step; when nothing changes, there is none.
    pub fn project_settings_set(&mut self, changes: &[(String, String)]) -> CommandOut {
        if self.doc.kloxy.is_none() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.doc.proposal.is_open() {
            return out(self, false, PROPOSAL_OPEN, vec![]);
        }
        let plan = match pd::plan_settings(changes) {
            Ok(p) => p,
            Err(e) => return out(self, false, e, vec![]),
        };
        let tags = |w: &Workspace| -> std::collections::HashMap<kxmodel::TagId, String> { w.doc.devices().tagged().map(|d| (d.id(), d.tag().to_string())).collect() };
        let before = tags(self);
        let page = self.doc.page_nums().first().copied().unwrap_or(0);
        match self.doc.edit_kloxy(page, false, |k| Ok(plan.apply_kloxy(k))) {
            Ok(done) if !done.value => out(self, true, "Einstellungen: nichts zu ändern.", vec![]),
            Ok(_) => {
                let after = tags(self);
                let renamed = after.iter().filter(|(id, tag)| before.get(id).is_some_and(|b| b != *tag)).count();
                let more = if renamed > 0 { format!(" {renamed} Kennzeichen umbenannt, Rückgängig mit Strg+Z.") } else { String::new() };
                let pages = self.doc.page_nums();
                out(self, true, format!("Einstellungen gesetzt: {}.{more}", plan.names().join(", ")), pages)
            }
            Err(e) => out(self, false, e.to_string(), vec![]),
        }
    }

    /// Sets one setting of the project header for the settings registry: its message, or the reason it was refused.
    pub(crate) fn project_header_set(&mut self, key: &str, value: &str) -> Result<String, String> {
        let out = self.project_settings_set(&[(key.to_string(), value.to_string())]);
        if out.ok {
            Ok(out.message)
        } else {
            Err(out.message)
        }
    }
}

impl Document {
    /// Settings of the project (header of `main.ewm`). Single sheets have none: then everything is empty.
    pub fn project_settings(&self) -> ProjectSettings {
        match &self.kloxy {
            Some(k) => pd::settings_kloxy(k),
            None => pd::no_project_settings(),
        }
    }
}

/// Settings as a command (the command line and the AI call it; no ribbon command). Without an argument the values
/// as a message, otherwise `norm=DIN EN 61346;kennzeichen=knn_pre_upr_din;blattzahl=999;optionen=snap grid;hide=;profil=81346-2009`.
pub fn proj_settings(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.doc.kloxy.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    if args.is_empty() {
        let s = w.doc.project_settings();
        return out(w, true, pd::settings_summary(&s), vec![]);
    }
    if args.iter().any(|(k, _)| k.is_empty()) {
        return out(w, false, "Einstellungen: Angaben als „schlüssel=wert“, durch „;“ getrennt.", vec![]);
    }
    w.project_settings_set(&args)
}
