//! Settings of the project (`main.ewm` header): applying them in the workspace and the command.

use super::projdata::sidecar_changed;
use crate::base::args::parse_args;
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace, PROPOSAL_OPEN};
use kxdocs::project::{self as pd, ProjectSettings};

impl Workspace {
    /// Sets settings: pairs (key, value) as `kxdocs::project::plan_settings` checks them. Together they are one undo
    /// step; when nothing changes, none.
    pub fn project_settings_set(&mut self, changes: &[(String, String)]) -> CommandOut {
        if self.doc.session.is_none() {
            return self.kloxy_settings_set(changes);
        }
        let Some(s) = self.doc.session.as_ref() else { return out(self, false, "Kein Schema geöffnet.", vec![]) };
        if s.project().is_none() {
            return out(self, false, "Die Einstellungen stehen im Projekt (main.ewm); ein Einzelblatt hat keine.", vec![]);
        }
        if self.doc.proposal.is_open() {
            return out(self, false, PROPOSAL_OPEN, vec![]);
        }
        // check first, then change: a wrong input leaves everything as it was
        let plan = match pd::plan_settings(changes) {
            Ok(p) => p,
            Err(e) => return out(self, false, e, vec![]),
        };
        let s = self.doc.session.as_ref().expect("schema open: checked above");
        let differs = plan.header_differs(s.project().expect("project open: checked above"));
        let profile_differs = plan.profile_differs(s, self.doc.kp.as_ref());
        let rule_differs = plan.rule_differs(self.doc.kp.as_ref());
        if !differs && !profile_differs && !rule_differs {
            return out(self, true, "Einstellungen: nichts zu ändern.", vec![]);
        }
        let rule_before = (self.doc.tag_rule_on(), self.doc.tag_options());
        if differs || rule_differs {
            self.doc.checkpoint();
        }
        if rule_differs || (differs && plan.sets_format()) {
            // parts of the path rule in the sidecar belong to the same step
            self.doc.ensure_kp();
            self.doc.mark_side();
            if let Some(kp) = self.doc.kp.as_mut() {
                plan.apply_rule(kp);
            }
        }
        if differs {
            plan.apply_header(self.doc.session.as_mut().and_then(|s| s.project_mut()).expect("project open: checked above"));
            self.doc.touch_all();
        }
        // header `bmk` and the switch of the path rule agree; when the rule changes, it applies at once
        let mut renamed = 0;
        if differs || rule_differs {
            // an own pattern decides the kind in the header (letter first = kbs), so EWF reads the same
            if let Some(p) = plan.pattern.as_ref().filter(|p| !p.is_empty()) {
                if kxmodel::pathtags::mode_pattern(&self.doc.tag_mode()).is_some() {
                    crate::commands::set_tag_mode_header(self, if p.starts_with("{bk}") { "kbs" } else { "bks" });
                }
            }
            let on = kxmodel::pathtags::mode_pattern(&self.doc.tag_mode()).is_some();
            if let Some(kp) = self.doc.kp.as_mut() {
                if plan.sets_format() {
                    kp.tag_rule = if on { "pfad".into() } else { String::new() };
                }
            }
            if (self.doc.tag_rule_on(), self.doc.tag_options()) != rule_before {
                if let Some(rep) = self.doc.apply_tag_rule() {
                    renamed = rep.renamed.len();
                }
                self.doc.touch_all();
            }
            sidecar_changed(&self.doc);
        }
        if let Some(id) = plan.profile.clone() {
            if let Some(s) = self.doc.session.as_mut() {
                s.tag_profile = kxewf::session::designation::Profile::from_id(&id);
            }
            if let Some(kp) = self.doc.ensure_kp() {
                kp.tag_profile = id;
            }
            sidecar_changed(&self.doc);
        }
        let ch = if differs || rule_differs { self.doc.page_nums() } else { vec![] };
        let mut names = plan.names();
        if rule_differs {
            names.push(format!("Pfadregel {}", self.doc.tag_pattern()));
        }
        let more = if renamed > 0 { format!(" {renamed} Kennzeichen umbenannt, Rückgängig mit Strg+Z.") } else { String::new() };
        out(self, true, format!("Einstellungen gesetzt: {}.{more}", names.join(", ")), ch)
    }
}

impl Workspace {
    /// [`Workspace::project_settings_set`] on a kloxy project: the header record and the path rule change in one undo step,
    /// the tags follow the rule in the same step.
    fn kloxy_settings_set(&mut self, changes: &[(String, String)]) -> CommandOut {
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
        match (&self.session, &self.kloxy) {
            (None, Some(k)) => pd::settings_kloxy(k),
            _ => pd::settings(self.session.as_ref(), self.kp.as_ref()),
        }
    }
}

/// Settings as a command (the command line and the AI call it; no ribbon command). Without an argument the values
/// as a message, otherwise `norm=DIN EN 61346;kennzeichen=knn_pre_upr_din;blattzahl=999;optionen=snap grid;hide=;profil=81346-2009`.
pub fn proj_settings(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.doc.session.is_none() && w.doc.kloxy.is_none() {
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
