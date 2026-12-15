//! Changing a setting by key in one of its layers: what the window, the AI and the command line call.

use super::cx::Cx;
use super::def::{Level, Scope};
use super::view::{find, view, SettingView};
use crate::commands::CommandOut;
use crate::out::{no, out_plain};
use crate::workspace::{Workspace, PROPOSAL_OPEN};
use serde_json::Value;

impl Workspace {
    /// The settings as the window shows them for the open project; `level` limits to one level, `query` searches all.
    pub fn setting_view(&self, level: Option<Level>, query: &str) -> Vec<SettingView> {
        view(&Cx::of(&self.doc), level, query)
    }

    /// Sets the value of a setting in one layer, or takes it away (`None`: the layer leaves it to the level above). A value
    /// the company locked cannot be set in a project; the company's own values are only changed by a standard manager, and
    /// never by the AI.
    pub fn setting_set(&mut self, key: &str, scope: Scope, value: Option<Value>, note: &str) -> CommandOut {
        let Some(d) = find(key) else { return no(self, format!("Einstellung „{key}“ gibt es nicht.")) };
        if !d.has_scope(scope) {
            return no(self, format!("{} lässt sich nicht {} einstellen.", d.meta().label, scope_words(scope)));
        }
        match scope {
            Scope::User => {
                let result = match &value {
                    Some(v) => d.set_user_json(&mut super::current(), v).and_then(|_| super::mutate(|s| drop(d.set_user_json(s, v)), d.meta().key == super::PATHS_COMPANY_DIR.meta.key).map(|_| ())),
                    None => Err(format!("{}: der Benutzer hat immer einen Wert.", d.meta().label)),
                };
                match result {
                    Ok(()) => out_plain(self, true, format!("{} gesetzt.", d.meta().label)),
                    Err(e) => no(self, e),
                }
            }
            Scope::Company => {
                if crate::docs::projdata::ai_origin() {
                    return no(self, "Die KI ändert keine Werte der Firma; das macht die Person, die den Standard pflegt.");
                }
                if !super::PATHS_STANDARD_MANAGER.value() {
                    return no(self, "Die Werte der Firma ändert nur, wer den Firmenstandard pflegt (Einstellungen › Daten).");
                }
                let dir = crate::docs::projdata::company_dir();
                match d.set_company_json(&dir, value.as_ref(), note) {
                    Ok(()) => {
                        self.doc.refresh_numbering();
                        out_plain(self, true, format!("{} für die Firma gesetzt.", d.meta().label))
                    }
                    Err(e) => no(self, e),
                }
            }
            Scope::Project => {
                if self.doc.proposal.is_open() {
                    return no(self, PROPOSAL_OPEN);
                }
                if Cx::of(&self.doc).company().locks(key) && d.meta().lockable {
                    return no(self, format!("{} ist von der Firma festgelegt.", d.meta().label));
                }
                let step = self.doc.kloxy_mark();
                match d.set_project_json(self, value.as_ref()) {
                    Ok(message) => {
                        self.doc.refresh_numbering();
                        // a change that made a step may have reached every sheet (the tags follow a rule)
                        let changed = if self.doc.kloxy_mark() != step { self.doc.page_nums() } else { vec![] };
                        crate::out::out(self, true, message, changed)
                    }
                    Err(e) => no(self, e),
                }
            }
        }
    }

    /// Fixes the value of a setting for the company's projects, or frees it again.
    pub fn setting_lock(&mut self, key: &str, on: bool) -> CommandOut {
        let Some(d) = find(key) else { return no(self, format!("Einstellung „{key}“ gibt es nicht.")) };
        if crate::docs::projdata::ai_origin() {
            return no(self, "Die KI legt keine Werte für die Firma fest.");
        }
        if !super::PATHS_STANDARD_MANAGER.value() {
            return no(self, "Werte für die Projekte festlegen darf nur, wer den Firmenstandard pflegt.");
        }
        let dir = crate::docs::projdata::company_dir();
        let note = format!("{} {}", d.meta().label, if on { "festgelegt" } else { "freigegeben" });
        match d.lock_company(&dir, on, &note) {
            Ok(()) => {
                self.doc.refresh_numbering();
                out_plain(self, true, format!("{} {}.", d.meta().label, if on { "für die Projekte festgelegt" } else { "für die Projekte freigegeben" }))
            }
            Err(e) => no(self, e),
        }
    }
}

fn scope_words(s: Scope) -> &'static str {
    match s {
        Scope::User => "für den Benutzer",
        Scope::Company => "für die Firma",
        Scope::Project => "im Projekt",
    }
}
