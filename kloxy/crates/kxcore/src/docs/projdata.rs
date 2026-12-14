//! Project commands in the workspace; the dialogs read and plan through `kxdocs::project`, the domain logic is in
//! `kxsdk::project::sidecar`, `kxsdk::standard::company` and `kxewf::session`:
//!
//! * `proj.data` (project data): read and set the attributes of the project (number, customer, author …) and write
//!   them into the title block of the schema. A kloxy schematic keeps the three project texts and the other attributes in
//!   its project file.
//! * `proj.company` (company profile): company texts, logo, default form in the company folder; apply to the schema.
//! * `proj.translate` (translate): replace fixed texts with a table `Texte_xx.txt` (in `projtrans.rs`).
//! * `view.grid` (grid): only the switch (`grid_toggle`); the caller holds the state.
//! * settings of the project in `main.ewm` (header: standard, tag format, sheet count, options).
//!
//! The path check for AI calls (`path_allowed`, `AiOrigin`) is in `pathguard.rs`; this module passes it and
//! `projtrans.rs` on as `kxcore::projdata::…`.
//!
//! Changes to the schema are one undo step; when a command changes nothing, the step is taken away again.
//! Sidecar (`<name>.kx.json`) is saved with the schematic, the company folder at once, without a snapshot. Parameters come as
//! text in `arg`: `key=value` separated by `;`.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace, PROPOSAL_OPEN};
use kxdocs::project::{self as pd, ProjectData};
use kxsdk::project::sidecar::{Attribute, Target};

pub(crate) use super::company::replace_company_dir_here;
pub use super::company::{company_dir, company_save, company_set_logo, proj_company, set_company_dir, CompanyDirHere, CompanyInfo};
pub use super::projsettings::proj_settings;
pub use crate::docs::pathguard::*;
pub use crate::docs::projtrans::*;

/// The sidecar changed: it is written with the schematic.
pub(crate) fn sidecar_changed(doc: &Document) {
    doc.kp_changed();
}

impl Workspace {
    /// Project data for the dialog: attributes of the sidecar (or the defaults, filled from the schema).
    pub fn project_data(&self) -> ProjectData {
        if let Some(k) = &self.doc.kloxy {
            let first = self.doc.page_nums().first().and_then(|n| self.doc.model(*n));
            let page = self.view.sel_page();
            let current = if page > 0 { self.doc.model(page) } else { first.clone() };
            return pd::kloxy_data(k.project_texts(), k.attributes(), first.as_deref(), current.as_deref());
        }
        pd::project_data(self.doc.session.as_ref(), self.doc.kp.as_ref(), self.doc.path.as_deref(), self.view.sel_page())
    }

    /// Replaces the attributes (the dialog „Projektdaten“ sends the whole table), saves them in the sidecar and, with
    /// `apply`, writes them into the schema. One undo step, also without `apply` (the sidecar and the project file go
    /// back with it); „nothing changed“ makes no step.
    pub fn project_data_set(&mut self, attributes: Vec<Attribute>, apply: bool) -> CommandOut {
        if !self.doc.is_open() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.doc.proposal.is_open() {
            return out(self, false, PROPOSAL_OPEN, vec![]);
        }
        if self.doc.kloxy.is_some() {
            return self.project_attributes_set(&attributes, apply);
        }
        let is_project = self.doc.session.as_ref().is_some_and(|s| s.project().is_some());
        if let Err(e) = pd::check_targets(is_project, &attributes) {
            return out(self, false, e, vec![]);
        }
        let Some(kp) = self.doc.ensure_kp() else { return out(self, false, "Kein Schema geöffnet.", vec![]) };
        let changed_kp = kp.attributes != attributes;
        // labels whose value changed: a project field among them changes the project or deviates from it
        let changed: Vec<String> =
            attributes.iter().filter(|a| !kp.attributes.iter().any(|b| b.label.trim() == a.label.trim() && b.value.trim() == a.value.trim())).map(|a| a.label.trim().to_string()).collect();
        // one undo step for the attributes, the title blocks and the project file
        self.doc.checkpoint();
        if changed_kp {
            self.doc.mark_side();
        }
        if let Some(kp) = self.doc.kp.as_mut() {
            kp.attributes = attributes;
        }
        sidecar_changed(&self.doc);
        if !apply {
            // a header text not yet in the schematic is no change of the schematic, so it does not reach the project
            let in_project = self.project_fields_changed(&changed);
            if !changed_kp {
                self.doc.drop_checkpoint();
            }
            let m = if changed_kp { "Projektdaten gespeichert (noch nicht ins Schema geschrieben)." } else { "Projektdaten unverändert." };
            return out(self, true, format!("{m}{in_project}"), vec![]);
        }
        let r = {
            let kp = self.doc.kp.clone().unwrap_or_default();
            kp.apply(self.doc.session.as_mut().expect("schema open: checked above in this function"))
        };
        match r {
            Ok(0) => {
                let in_project = self.project_fields_changed(&changed);
                if !changed_kp {
                    self.doc.drop_checkpoint();
                }
                out(self, true, format!("Projektdaten gespeichert; im Schema stand schon alles so.{in_project}"), vec![])
            }
            Ok(n) => {
                self.doc.touch_all();
                let in_project = self.project_fields_changed(&changed);
                let ch = self.doc.page_nums();
                out(self, true, format!("Projektdaten übernommen ({n} Texte geändert). Mit Speichern ins Schema schreiben.{in_project}"), ch)
            }
            Err(e) => {
                self.rollback();
                out(self, false, format!("Projektdaten konnten nicht übernommen werden: {e}"), vec![])
            }
        }
    }
}

impl Workspace {
    /// [`Workspace::project_data_set`] on a kloxy schematic: the three project texts and the other attributes are kept
    /// in the project; with `apply` the attributes with a free field are written into that field on every sheet. One undo
    /// step. They are written to the file by saving.
    fn project_attributes_set(&mut self, attributes: &[Attribute], apply: bool) -> CommandOut {
        let (texts, rows) = match pd::kloxy_attributes(attributes) {
            Ok(t) => t,
            Err(e) => return out(self, false, e, vec![]),
        };
        let values: Vec<([f64; 4], String)> = if apply { rows.iter().filter_map(|r| r.field.as_ref().map(|f| (f.rect, r.value.trim().to_string()))).collect() } else { Vec::new() };
        let page = self.doc.page_nums().first().copied().unwrap_or(0);
        // labels whose value changed: a project field among them changes the project or deviates from it
        let was = self.project_data().attributes;
        let changed: Vec<String> =
            attributes.iter().filter(|a| !was.iter().any(|b| b.label.trim() == a.label.trim() && b.value.trim() == a.value.trim())).map(|a| a.label.trim().to_string()).collect();
        // one undo step for the project values and the project file
        let stepped = self.begin_project_step();
        let done = self.doc.edit_kloxy(page, true, |k| {
            let mut changed = k.set_project_texts(texts)?;
            changed |= k.set_attributes(rows);
            changed |= write_fields(k, &values)?;
            Ok(changed)
        });
        match done {
            Ok(e) if e.value => {
                let in_project = self.project_fields_changed(&changed);
                let ch = self.doc.page_nums();
                out(self, true, format!("Projektdaten übernommen. Mit Speichern ins Schema schreiben.{in_project}"), ch)
            }
            Ok(_) => {
                if stepped {
                    self.doc.drop_project_step();
                }
                out(self, true, "Projektdaten unverändert.", vec![])
            }
            Err(e) => {
                if stepped {
                    self.doc.rollback_project_step();
                }
                out(self, false, format!("Projektdaten konnten nicht übernommen werden: {e}"), vec![])
            }
        }
    }
}

/// Writes `values` into the free fields of every sheet of the schematic they belong to; returns whether a field changed.
pub(crate) fn write_fields(s: &mut dyn kxmodel::edit::Schematic, values: &[([f64; 4], String)]) -> Result<bool, kxmodel::edit::EditError> {
    if values.is_empty() {
        return Ok(false);
    }
    let numbers: Vec<i64> = s.sheets().iter().map(|x| x.number).collect();
    let mut models = Vec::new();
    for n in numbers {
        if let Some(m) = s.open_sheet(n).and_then(|id| s.sheet(id)) {
            models.push((n, m));
        }
    }
    let plan = kxmodel::form::plan_fields(models.iter().map(|(n, m)| (*n, &**m)), values);
    for (page, id, text) in &plan {
        kxsdk::ops::set_text(s, *page, *id, text)?;
    }
    Ok(!plan.is_empty())
}

/// `proj.data` (project data). Without an argument (or `lesen`): the attributes as a message. Otherwise
/// `attribute=value;…` (label as in the dialog, case ignored, a beginning is enough; short names `nummer`, `name`,
/// `web`; `+New attribute=value` adds an attribute without a target), then written into the schema (`anwenden=nein`
/// saves only in the sidecar). The targets (project header, form field) stay as they are; changing them goes through
/// `Workspace::project_data_set`.
pub fn proj_data(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let apply = get(&args, &["anwenden", "übernehmen", "uebernehmen"]).map(|v| !matches!(v.to_lowercase().as_str(), "nein" | "n" | "0" | "aus" | "false")).unwrap_or(true);
    let sets: Vec<&(String, String)> = args.iter().filter(|(k, _)| !k.is_empty() && !["anwenden", "übernehmen", "uebernehmen"].contains(&k.as_str())).collect();
    let d = w.project_data();
    if sets.is_empty() {
        return out(w, true, format!("Projektdaten: {}", pd::attribute_list(&d.attributes)), vec![]);
    }
    let mut attrs = d.attributes;
    let mut added: Vec<String> = Vec::new();
    for (k, v) in sets {
        if let Some(name) = k.strip_prefix('+') {
            let label = name.trim();
            if label.is_empty() || attrs.iter().any(|a| a.label.trim().eq_ignore_ascii_case(label)) {
                return out(w, false, format!("„{label}“ gibt es schon oder hat keinen Namen."), vec![]);
            }
            // the case of the input stays: the key is lower case, the original is in `arg`
            let orig = arg
                .unwrap_or("")
                .split(';')
                .map(str::trim)
                .find_map(|t| t.split_once('=').filter(|(kk, _)| kk.trim().to_lowercase() == *k).map(|(kk, _)| kk.trim().trim_start_matches('+').to_string()))
                .unwrap_or_else(|| label.to_string());
            attrs.push(Attribute { label: orig.clone(), value: v.clone(), target: Target::None });
            added.push(orig);
            continue;
        }
        match pd::find_attr(&attrs, k) {
            Some(i) => attrs[i].value = v.clone(),
            None => {
                let names: Vec<&str> = attrs.iter().map(|a| a.label.trim()).collect();
                return out(w, false, format!("Attribut „{k}“ gibt es nicht. Vorhanden: {}. Neues mit „+{k}=Wert“.", names.join(", ")), vec![]);
            }
        }
    }
    let mut r = w.project_data_set(attrs, apply);
    if r.ok && !added.is_empty() {
        r.message = format!("{} Neu: {}.", r.message, added.join(", "));
    }
    r
}

/// Switch of `view.grid`: `current` is the state now, `arg` `an`/`aus` (otherwise toggle).
/// Returns the new state and the message. The state (`ToolState.show_grid`) is the caller's.
pub fn grid_toggle(current: bool, arg: Option<&str>) -> (bool, String) {
    let on = match arg.map(|a| a.trim().to_lowercase()).as_deref() {
        Some("an" | "ein" | "1" | "ja" | "true") => true,
        Some("aus" | "0" | "nein" | "false") => false,
        _ => !current,
    };
    (on, format!("Raster: {}", if on { "an" } else { "aus" }))
}
