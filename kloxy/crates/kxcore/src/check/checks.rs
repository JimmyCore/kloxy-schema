//! Checks: designation letters by profile, channel texts of the I/O boxes and the pipe network of the principle sheets.
//! The domain logic is in the model (designation, channel texts) and `kxsdk::api::principle::graph`. Checking changes
//! nothing; only switching and correcting are one undo step each. Corrections go by the number of the check (`gen` must still match: when the
//! schema changed meanwhile, nothing changes and the UI checks again).

use super::catalogue::{finding_on_first_sheet, Run};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace, PROPOSAL_OPEN};
use kxmodel::designation::{check_register, Profile};
use kxmodel::edit::{Edit, EditError, Schematic};
use kxmodel::norm::{Finding as Found, Group, RuleId};
use kxmodel::symbol::SymbolDefinition;
use serde::Serialize;

/// State of the check and simulation views in the core.
#[derive(Default)]
pub struct CheckRt {
    pub(crate) sim: crate::check::sim::SimRt,
    pub(crate) rev: kxdocs::revview::RevView,
    /// potentials of a kloxy project and the change counter they are built at
    pub(crate) potentials: Option<(u64, std::sync::Arc<kxmodel::Potentials>)>,
    /// channel report of a kloxy project and the change counter it is built at
    pub(crate) chan: Option<(u64, std::sync::Arc<kxmodel::chantext::ChanReport>)>,
}

/// A finding of a check. `idx` is the number in the list (for „Korrigieren“), `fix` the label of the button.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Finding {
    pub idx: usize,
    pub rule: String,
    /// "fehler", "warnung" or "hinweis"
    pub severity: &'static str,
    pub page: i64,
    pub objs: Vec<kxmodel::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    pub fix: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Findings {
    /// state of the schema at the check
    pub gen: u64,
    pub items: Vec<Finding>,
    /// note when there was nothing to check (no principle sheet, no project …)
    pub note: String,
}

pub(crate) fn find_symbol(libs: &[kxmodel::library::Library], id: &str) -> Option<SymbolDefinition> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    kxsdk::api::tools::find_symbol(libs, crate::base::symbols::SymbolBook::READ, id)
}

// ------------------------------------------------------------------ designation letters

#[derive(Serialize, Clone, Debug)]
pub struct DesigIssue {
    pub ken: i64,
    pub tag: String,
    pub expected: String,
    pub page: i64,
    pub sym: kxmodel::PlacementId,
}

#[derive(Serialize, Clone, Debug)]
pub struct DesigOut {
    pub is_project: bool,
    /// the checked profile
    pub profile: String,
    /// the project's profile (settings)
    pub current: String,
    pub profiles: Vec<(String, String)>,
    pub issues: Vec<DesigIssue>,
    /// what the rules of the documents found: sheet order, document kinds, title block fields
    pub documents: Vec<Finding>,
    pub gen: u64,
}

fn find_profile(id: &str) -> Option<Profile> {
    let id = id.trim();
    Profile::ALL.into_iter().find(|p| p.id() == id || p.name().eq_ignore_ascii_case(id))
}

impl Document {
    /// The letter profile the tags of the project follow (an id of `Profile`).
    pub fn tag_profile(&self) -> String {
        let id = match &self.kloxy {
            Some(k) => k.tag_profile().to_string(),
            None => self.project_settings().tag_profile,
        };
        if id.is_empty() {
            Profile::default().id().to_string()
        } else {
            id
        }
    }
}

impl Workspace {
    /// Switches the designation letters of all devices to the profile and renumbers per letter; remembers the profile in the
    /// project. One undo step; nothing to change means no step.
    pub fn designation_apply(&mut self, profile: &str) -> CommandOut {
        let Some(prof) = find_profile(profile) else {
            return out(self, false, format!("Profil „{}“ gibt es nicht. Möglich: {}.", profile.trim(), Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>().join(", ")), vec![]);
        };
        if !self.doc.is_open() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if !self.doc.has_project() {
            return out(self, false, "Kennbuchstaben gibt es nur in einem Schema, nicht im Einzelblatt.", vec![]);
        }
        if self.doc.proposal.is_open() {
            return out(self, false, PROPOSAL_OPEN, vec![]);
        }
        let n_issues = check_register(&self.doc.devices(), prof).len();
        if n_issues == 0 {
            let r = self.remember_profile_alone(prof);
            return out(self, r.is_ok(), format!("Alle Kennzeichen entsprechen schon dem Profil {}.{}", prof.name(), r.err().map(|e| format!(" {e}")).unwrap_or_default()), vec![]);
        }
        let per_plant = false;
        let Some(page) = self.doc.page_nums().first().copied() else { return out(self, false, "Kein Schema geöffnet.", vec![]) };
        let done = self.doc.edit_kloxy(page, false, |k| {
            let n = kxsdk::api::plant::designation::apply_profile(k, prof, per_plant)?;
            k.set_tag_profile(prof.id());
            Ok(n)
        });
        match done {
            Ok(e) => {
                self.doc.touch_all();
                let ch = self.doc.page_nums();
                out(self, true, format!("{} Kennzeichen auf {} umgestellt. Mit Speichern ins Schema schreiben.", e.value, prof.name()), ch)
            }
            Err(e) => out(self, false, format!("Umstellen fehlgeschlagen: {e}"), vec![]),
        }
    }

    /// Sets the letter profile of the project and leaves the tags as they are: new devices follow it, the check shows what
    /// differs. One undo step.
    pub(crate) fn designation_keep(&mut self, profile: &str) -> CommandOut {
        let Some(prof) = find_profile(profile) else {
            return out(self, false, format!("Profil „{}“ gibt es nicht. Möglich: {}.", profile.trim(), Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>().join(", ")), vec![]);
        };
        if !self.doc.has_project() {
            return out(self, false, "Kennbuchstaben gibt es nur in einem Schema, nicht im Einzelblatt.", vec![]);
        }
        match self.remember_profile_alone(prof) {
            Ok(()) => out(self, true, format!("Profil {} gesetzt.", prof.name()), vec![]),
            Err(e) => out(self, false, e, vec![]),
        }
    }

    /// Sets the profile of a project whose tags already follow it. The change of the profile alone is a step (it is part
    /// of the project file).
    fn remember_profile_alone(&mut self, prof: Profile) -> Result<(), String> {
        if self.doc.tag_profile() == prof.id() {
            return Ok(());
        }
        let page = self.doc.page_nums().first().copied().ok_or("Kein Schema geöffnet.")?;
        self.doc.edit_kloxy(page, false, |k| Ok(k.set_tag_profile(prof.id()))).map(|_| ()).map_err(|e| e.to_string())
    }
}

/// `check.designations`: without an argument the differences from the project's profile as a message; `profil=81346-2009`
/// checks against another profile.
pub fn check_designations_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let id = arg.map(|a| a.trim().trim_start_matches("profil=").trim().to_string()).filter(|a| !a.is_empty());
    if let Some(p) = &id {
        if find_profile(p).is_none() {
            return out(w, false, format!("Profil „{p}“ gibt es nicht. Möglich: {}.", Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>().join(", ")), vec![]);
        }
    }
    let r = w.doc.designation_check(id.as_deref());
    if !r.is_project {
        return out(w, false, "Kennbuchstaben gibt es nur in einem Schema, nicht im Einzelblatt.", vec![]);
    }
    let name = find_profile(&r.profile).map(|p| p.name()).unwrap_or("");
    let documents = if r.documents.is_empty() {
        String::new()
    } else {
        let first: Vec<&str> = r.documents.iter().take(3).map(|f| f.text.as_str()).collect();
        format!(" Dokumente: {}: {}{}", count(r.documents.len(), "Befund", "Befunde"), first.join("; "), if r.documents.len() > 3 { " …" } else { "" })
    };
    if r.issues.is_empty() {
        return out(w, true, format!("Alle Kennzeichen entsprechen dem Profil {name}.{documents}"), vec![]);
    }
    let sample: Vec<String> = r.issues.iter().take(6).map(|i| format!("{} → {}", i.tag, i.expected)).collect();
    out(w, true, format!("{} Kennzeichen weichen vom Profil {name} ab: {}{}{documents}", r.issues.len(), sample.join(", "), if r.issues.len() > 6 { " …" } else { "" }), vec![])
}

/// `proj.designations.apply`: the argument is the profile (`din40719`, `81346-2009`, `81346-2020`).
pub fn designations_apply_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let id = arg.map(|a| a.trim().trim_start_matches("profil=").trim().to_string()).unwrap_or_default();
    if id.is_empty() {
        return out(w, false, format!("Kein Profil angegeben. Möglich: {}.", Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>().join(", ")), vec![]);
    }
    w.designation_apply(&id)
}

// ------------------------------------------------------------------ channel texts

/// Sets the text of one repair. The data point text of a PLC channel is a numbered text of its placement (a kloxy store keeps
/// it in the register as well); any other text is set as it is.
fn set_repaired_text(s: &mut dyn Schematic, channels: &std::collections::HashMap<kxmodel::PlacementId, Option<String>>, fix: &kxmodel::chantext::TextFix) -> Result<(), EditError> {
    let sheet = s.open_sheet(fix.page).ok_or(EditError::Refused(format!("Blatt {} gibt es nicht.", fix.page)))?;
    let m = s.sheet(sheet).ok_or(EditError::NoSheet(sheet))?;
    let numbered = match (m.device_of(fix.obj).and_then(|d| d.placement), m.field_of(fix.obj)) {
        (Some(p), Some(kxmodel::Field::Text(n))) if channels.contains_key(&p) => Some(*n),
        _ => None,
    };
    match numbered {
        Some(number) => s.apply(&Edit::SetNumberedText { sheet, device: fix.obj, number, text: fix.text.clone() }).map(|_| ()),
        None => kxsdk::api::ops::set_text(s, fix.page, fix.obj, &fix.text),
    }
}

impl Workspace {
    /// Corrects channel texts: one finding (`idx`) or all with a correction. One undo step.
    pub fn chan_fix(&mut self, gen: u64, idx: Option<usize>) -> CommandOut {
        if !self.doc.is_open() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.doc.proposal.is_open() {
            return out(self, false, PROPOSAL_OPEN, vec![]);
        }
        if gen != self.doc.gen {
            return out(self, false, "Das Schema wurde seither geändert: erst erneut prüfen.", vec![]);
        }
        let r = match self.doc.chan_report() {
            Ok(r) => r,
            Err(e) => return out(self, false, e, vec![]),
        };
        // findings after the channel texts: references principle ↔ electrical
        let xf = self.doc.xref_findings(&r);
        let base = r.findings.len();
        if let Some(i) = idx.filter(|i| *i >= base) {
            use kxsdk::api::principle::xrefs::XrefFix;
            let Some(fix) = xf.get(i - base).and_then(|f| f.fix.clone()) else { return out(self, false, "Dieser Befund lässt sich nicht automatisch korrigieren.", vec![]) };
            return match fix {
                XrefFix::Link { page, sym, ken } => crate::plant::principle_marks::link_at(self, page, sym, Some(ken)),
                XrefFix::SetText { page, obj, text } => match self.doc.edit(page, |s| kxsdk::api::ops::set_text(s, page, obj, &text)) {
                    Ok(_) => out(self, true, "Verweis zurückgesetzt.", vec![page]),
                    Err(e) => out(self, false, e.to_string(), vec![]),
                },
                XrefFix::Delete { page, obj } => match self.doc.edit(page, |s| kxsdk::api::ops::delete(s, page, &[obj]).map(|_| ())) {
                    Ok(_) => out(self, true, "Verweistext gelöscht.", vec![page]),
                    Err(e) => out(self, false, e.to_string(), vec![]),
                },
            };
        }
        let fixes: Vec<kxmodel::chantext::TextFix> = match idx {
            Some(i) => match r.findings.get(i).and_then(|f| f.fix.as_ref()) {
                Some(f) => f.1.clone(),
                None => return out(self, false, "Dieser Befund lässt sich nicht automatisch korrigieren.", vec![]),
            },
            None => r.findings.iter().filter_map(|f| f.fix.as_ref()).flat_map(|f| f.1.clone()).collect(),
        };
        if fixes.is_empty() {
            return out(self, true, "Kanaltexte: nichts zu korrigieren.", vec![]);
        }
        let first = fixes[0].page;
        let channels = r.tokens.clone();
        let set = self.doc.edit(first, |s| Ok(fixes.iter().filter(|f| set_repaired_text(s, &channels, f).is_ok()).count()));
        let n = set.map(|e| e.value).unwrap_or(0);
        if n == 0 {
            return out(self, true, "Kanaltexte: nichts geändert.", vec![]);
        }
        let mut pages: Vec<i64> = fixes.iter().map(|f| f.page).collect();
        pages.sort();
        pages.dedup();
        let missed = if n < fixes.len() { format!(" {} liessen sich nicht ändern.", fixes.len() - n) } else { String::new() };
        out(self, true, format!("Kanaltexte: {n} Texte korrigiert (ein Rückgängig-Schritt).{missed}"), pages)
    }

    // -------------------------------------------------------------- pipe network
}

impl Document {
    /// Checks the channel texts of the I/O boxes (data point text against the connected device), and the references principle ↔ electrical.
    pub fn chan_check(&mut self) -> Result<Findings, String> {
        self.run_group(Group::Texts).map(Run::listed)
    }

    /// The rules of the channel texts and the references principle ↔ electrical.
    pub(super) fn texts_run(&mut self, profile: &str) -> Result<Run, String> {
        let r = self.chan_report()?;
        let mut findings: Vec<Found> = r.findings.iter().map(|f| f.finding()).collect();
        let client = match profile {
            "bern" | "uzh" => Some(crate::settings::profiles::shipped()?.into_iter().find(|p| p.id == profile && p.client).ok_or_else(|| format!("Kundenprofil {profile} fehlt."))?),
            _ => None,
        };
        for (page, sym, text) in self.profile_findings(client.as_ref(), &r) {
            let objs = sym.map(|s| self.symbols_of_views(page, &[s])).unwrap_or_default();
            let mut f = Found::new(RuleId::TextCodeMismatch, page, objs, None, text);
            if client.is_some() {
                f.severity = kxmodel::norm::Severity::Error;
            }
            findings.push(f);
        }
        findings.extend(self.xref_findings(&r).iter().map(|f| f.finding()));
        findings.extend(self.reference_findings());
        let note = if r.tokens.is_empty() && findings.is_empty() { "Keine E/A-Boxen (Kanäle) und keine Verweise ins Prinzipschema.".to_string() } else { String::new() };
        Ok(Run { gen: self.gen, findings, note })
    }

    /// Checks the pipe network of all principle sheets: open ports, media, match with the plant model.
    pub fn pipe_check(&mut self) -> Result<Findings, String> {
        self.run_group(Group::Pipes).map(Run::listed)
    }

    /// The rules of the pipe network. Media and the connection table come from the company folder.
    pub(super) fn pipes_run(&mut self) -> Result<Run, String> {
        let mut empty = true;
        let plant = self.plant_model();
        let mut findings: Vec<Found> = Vec::new();
        self.visit_process_graphs(|g| {
            empty = false;
            let page = g.page;
            let model = plant.as_deref().map(|p| kxsdk::api::principle::graph::check_model(&g, p)).unwrap_or_default();
            findings.extend(g.findings.iter().chain(&model).map(|f| f.finding(page)));
            Ok(())
        })?;
        let note = if empty { "Kein Prinzipblatt im Schema.".to_string() } else { String::new() };
        Ok(Run { gen: self.gen, findings, note })
    }

    fn visit_process_graphs(&self, mut visit: impl FnMut(kxsdk::api::principle::graph::PGraph) -> Result<(), String>) -> Result<(), String> {
        use kxsdk::api::principle::media::MediaTable;
        use kxsdk::api::principle::ports::PortTable;
        let company = crate::docs::projdata::company_dir();
        let table = MediaTable::load(&company);
        let ports = PortTable::load(&company.join("Symbole"));
        let libs = self.book.libraries().to_vec();
        let find = |id: &str| find_symbol(&libs, id);
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        let pages = self.principle_pages();
        let devs = self.devices();

        for page in pages {
            let sheet = self.model(page).ok_or_else(|| format!("Prinzipblatt {page} fehlt."))?;
            visit(kxsdk::api::principle::graph::build_from(page, &sheet, &devs, &self.appearances(page), &table, &ports, &find))?;
        }
        Ok(())
    }
    pub fn process_network(&self) -> Result<kxsdk::api::principle::graph::branches::Network, String> {
        let mut network = kxsdk::api::principle::graph::branches::Network::default();
        self.visit_process_graphs(|g| network.replace(g))?;
        Ok(network)
    }
    /// The wiring rules over all sheets: connections of the devices against what their types say.
    fn wiring_check(&self) -> Vec<kxsdk::api::rules::wiring::WiringFinding> {
        if !self.has_project() {
            return vec![];
        }
        let devs = self.devices();
        let facts = crate::commands::devices::facts_of(None, &devs);
        if facts.is_empty() {
            return vec![];
        }
        let models = self.sheet_models();
        let views: Vec<kxsdk::api::checks::attributes::SheetView> = models.iter().map(|(id, page, sheet)| kxsdk::api::checks::attributes::SheetView { id: *id, page: *page, sheet }).collect();
        let report = kxsdk::api::checks::attributes::check(&views, &devs);
        kxsdk::api::rules::wiring::check(&views, &devs, &report, &facts)
    }

    /// The symbols of the placements `views` on `page`.
    fn symbols_of_views(&self, page: i64, views: &[kxmodel::PlacementId]) -> Vec<kxmodel::ElementId> {
        self.model(page).map(|m| m.devices.iter().filter(|d| d.placement.is_some_and(|p| views.contains(&p))).map(|d| d.symbol).collect()).unwrap_or_default()
    }

    /// Checks the devices of the project: a connection shown on two views, a part symbol that belongs to no device, and
    /// the wiring rules.
    pub fn device_check(&mut self) -> Result<Findings, String> {
        self.run_group(Group::Devices).map(Run::listed)
    }

    /// The rules of the devices.
    pub(super) fn devices_run(&mut self) -> Result<Run, String> {
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        if !self.has_project() {
            return Ok(Run { gen: self.gen, findings: vec![], note: "Geräte gibt es nur in einem Schema, nicht im Einzelblatt.".into() });
        }
        let wiring = self.wiring_check();
        let devs = self.devices();
        let found = kxsdk::api::devices::findings(&devs);
        let mut items: Vec<Found> = Vec::with_capacity(found.len());
        for f in found {
            let pages_of = |views: &[kxmodel::PlacementId]| -> String {
                let mut pages: Vec<i64> = Vec::new();
                for p in views.iter().filter_map(|v| devs.placement(*v)).map(|p| p.page) {
                    if !pages.contains(&p) {
                        pages.push(p);
                    }
                }
                pages.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")
            };
            let tag_of = |device: kxmodel::DeviceId| devs.device(device).map(|d| d.tag.trim().trim_start_matches('-').to_string()).unwrap_or_default();
            let (views, text) = match &f {
                kxsdk::api::devices::DeviceFinding::ShownTwice { device, name, views } if views.windows(2).all(|w| w[0] == w[1]) => {
                    (views.clone(), format!("-{}: Anschluss {name} ist am selben Symbol {}-mal gezeichnet (Blatt {}).", tag_of(*device), views.len(), pages_of(&views[..1])))
                }
                kxsdk::api::devices::DeviceFinding::ShownTwice { device, name, views } => {
                    (views.clone(), format!("-{}: Anschluss {name} ist {}-mal gezeichnet (Blatt {}).", tag_of(*device), views.len(), pages_of(views)))
                }
                kxsdk::api::devices::DeviceFinding::Loose { view } => {
                    let pins: Vec<&str> = devs.placement(*view).map(|p| p.pins.iter().map(String::as_str).filter(|n| !n.trim().is_empty()).collect()).unwrap_or_default();
                    let what = if pins.is_empty() { String::new() } else { format!(" ({})", pins.join(", ")) };
                    (vec![*view], format!("Teilsymbol{what} gehört zu keinem Gerät: mit einem Gerät verknüpfen."))
                }
                kxsdk::api::devices::DeviceFinding::TagTwice { tag, views, .. } => (views.clone(), format!("Kennzeichen {tag} ist doppelt vergeben (Blatt {}).", pages_of(views))),
                kxsdk::api::devices::DeviceFinding::ContactNoCoil { view } => {
                    let (page, pins) = devs.placement(*view).map(|p| (p.page, p.pins.iter().map(String::as_str).filter(|n| !n.trim().is_empty()).collect::<Vec<_>>().join(", "))).unwrap_or_default();
                    let tag = devs.device_of(*view).map(|d| format!("-{} ", d.tag.trim().trim_start_matches('-'))).unwrap_or_default();
                    (vec![*view], format!("Kontakt {tag}({pins}) auf Blatt {page} hat keine Spule."))
                }
                kxsdk::api::devices::DeviceFinding::ChannelTwice { address, views } => {
                    let what = if address.is_empty() { "Ein Kanal".to_string() } else { format!("Kanal {address}") };
                    (views.clone(), format!("{what} ist mehrfach belegt (Blatt {}).", pages_of(views)))
                }
            };
            let page = views.first().and_then(|v| devs.placement(*v)).map(|p| p.page).unwrap_or(0);
            let objs = self.symbols_of_views(page, &views);
            items.push(Found::new(f.rule(), page, objs, None, text));
        }
        for f in wiring {
            items.push(finding_on_first_sheet(f.rule.rule(), f.severity, &f.objs, f.text));
        }
        // cards in slots: the first device named is where the finding shows
        for f in crate::commands::devices::seat_findings(&self.seats(), &devs) {
            let view = f.devices.first().and_then(|d| devs.placements_of(*d).min_by_key(|p| (p.role != kxmodel::Role::Main, p.id))).map(|p| (p.page, p.id));
            let Some((page, view)) = view else { continue };
            let objs = self.symbols_of_views(page, &[view]);
            items.push(Found::new(RuleId::DevSeat, page, objs, None, f.text));
        }
        // what the EWF project of a twin would not keep, to select it on its sheet
        if self.twin.is_some() {
            for l in self.twin_losses()?.entries {
                let rule = match l.kind {
                    kxadapter::ewf::LossKind::Attribute => RuleId::TwinOnlyHere,
                    kxadapter::ewf::LossKind::Differs => RuleId::TwinDiffers,
                    kxadapter::ewf::LossKind::Refused => RuleId::TwinRefused,
                };
                items.push(Found::new(rule, l.sheet.unwrap_or(0), l.element.into_iter().collect(), None, l.text));
            }
        }
        Ok(Run { gen: self.gen, findings: items, note: String::new() })
    }

    /// Frames of the symbols on `page` that belong to no device, for the `?` on the sheet.
    pub fn loose_marks(&mut self, page: i64) -> Vec<[f64; 4]> {
        if !self.has_project() {
            return vec![];
        }
        let views = kxsdk::api::devices::loose_on(&self.devices(), page);
        if views.is_empty() {
            return vec![];
        }
        let Some(m) = self.model(page) else { return vec![] };
        m.devices.iter().filter(|d| d.placement.is_some_and(|p| views.contains(&p))).filter_map(|d| m.extent(d.symbol)).collect()
    }

    /// Findings of the references principle ↔ electrical (`kxsdk::api::principle::xrefs`), empty without principle labels.
    /// The same on either store.
    fn xref_findings(&mut self, chan: &kxmodel::chantext::ChanReport) -> Vec<kxsdk::api::principle::xrefs::XrefFinding> {
        let plant = self.plant_model().map(std::borrow::Cow::into_owned).unwrap_or_default();
        if plant.princ_labels.is_empty() && self.principle_pages().is_empty() {
            return vec![];
        }
        let Some(s) = self.store() else { return vec![] };
        let arts = kxdocs::articles::articles_data(&crate::docs::articles::default_paths());
        let pvals = kxsdk::api::principle::label::collect_values(s, &plant, chan, &arts, &plant.princ_labels, &[]);
        let ptpls = crate::plant::plantcmd::princ_templates();
        kxsdk::api::principle::xrefs::findings(s, chan, &plant.princ_labels, &plant.elec_refs, &pvals, &ptpls)
    }

    /// The rule of the designation letters: the tags that differ from the project's profile.
    pub(super) fn designations_run(&mut self) -> Result<Run, String> {
        if !self.has_project() {
            return Err("Kennbuchstaben gibt es nur in einem Schema, nicht im Einzelblatt.".into());
        }
        let issues = self.designation_check(None).issues;
        let mut findings: Vec<Found> =
            issues.iter().map(|i| Found::new(RuleId::DesignationLetters, i.page, self.symbols_of_views(i.page, &[i.sym]), None, format!("{} → {}", i.tag, i.expected))).collect();
        findings.extend(self.document_findings());
        Ok(Run { gen: self.gen, findings, note: String::new() })
    }

    /// The rules of potentials, voltages and signals.
    pub(super) fn attributes_run(&mut self) -> Result<Run, String> {
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        let models = self.sheet_models();
        let views: Vec<kxsdk::api::checks::attributes::SheetView> = models.iter().map(|(id, page, sheet)| kxsdk::api::checks::attributes::SheetView { id: *id, page: *page, sheet }).collect();
        let report = kxsdk::api::checks::attributes::check(&views, &self.devices());
        let findings = report.findings.into_iter().map(|f| finding_on_first_sheet(f.rule.rule(), f.severity, &f.objs, f.text)).collect();
        Ok(Run { gen: self.gen, findings, note: String::new() })
    }

    /// Which tags differ from the profile? Without a profile the project's.
    pub fn designation_check(&self, profile: Option<&str>) -> DesigOut {
        let profiles = Profile::ALL.iter().map(|p| (p.id().to_string(), p.name().to_string())).collect();
        let is_project = self.has_project();
        let current = self.tag_profile();
        let prof = profile.and_then(find_profile).unwrap_or_else(|| Profile::from_id(&current));
        let issues = check_register(&self.devices(), prof).into_iter().map(|i| DesigIssue { ken: i.ken, tag: i.tag, expected: i.expected, page: i.page, sym: i.sym }).collect();
        let documents = if is_project { Run { gen: self.gen, findings: [self.document_findings(), self.form_findings()].concat(), note: String::new() }.listed().items } else { vec![] };
        DesigOut { is_project, profile: prof.id().to_string(), current, profiles, issues, documents, gen: self.gen }
    }
}

fn findings_msg(what: &str, f: &Findings) -> String {
    if !f.note.is_empty() {
        return format!("{what}: {}", f.note);
    }
    if f.items.is_empty() {
        return format!("{what}: keine Befunde.");
    }
    let (e, w) = (f.items.iter().filter(|x| x.severity == "fehler").count(), f.items.iter().filter(|x| x.severity == "warnung").count());
    format!("{what}: {} ({e} Fehler, {}).", count(f.items.len(), "Befund", "Befunde"), count(w, "Warnung", "Warnungen"))
}

/// `n` with the singular or plural noun.
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `check.texts`: checks channel texts; argument `korrigieren` corrects all findings with a correction.
pub fn check_texts_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if arg.map(|a| a.trim().eq_ignore_ascii_case("korrigieren")).unwrap_or(false) {
        let gen = w.doc.gen;
        return w.chan_fix(gen, None);
    }
    match w.doc.chan_check() {
        Ok(f) => out(w, true, findings_msg("Kanaltexte", &f), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `check.devices`: checks the devices (connections drawn twice, part symbols without a device, the wiring rules).
pub fn check_devices_cmd(w: &mut Workspace) -> CommandOut {
    match w.doc.device_check() {
        Ok(f) => out(w, true, findings_msg("Geräte", &f), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `check.pipes`: checks the pipe network of the principle sheets.
pub fn check_pipes_cmd(w: &mut Workspace) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    match w.doc.pipe_check() {
        Ok(f) => out(w, true, findings_msg("Rohrnetz", &f), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `check.forms`: the title blocks against ISO 7200 and the fields the profile asks to be filled. Checking changes
/// nothing.
pub fn check_forms_cmd(w: &mut Workspace) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    match w.doc.run_group(Group::Forms) {
        Ok(r) => {
            let f = r.listed();
            let first: Vec<&str> = f.items.iter().take(3).map(|i| i.text.as_str()).collect();
            let msg = if first.is_empty() { findings_msg("Schriftfelder", &f) } else { format!("{} {}", findings_msg("Schriftfelder", &f), first.join(" ")) };
            let page = w.view.page();
            let mut msg = msg;
            if let Some(sheet) = w.doc.model(page) {
                let warnings = crate::check::readability::print_warnings(&w.doc.devices(), &sheet, &w.doc.page_items(page), 1., 4.);
                if !warnings.is_empty() {
                    msg.push_str(&format!(" Druckbild Blatt {page} · {} Hinweise · {}", warnings.len(), warnings.iter().take(3).cloned().collect::<Vec<_>>().join(" · ")));
                }
            }
            out(w, true, msg, vec![])
        }
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `check.attributes`: potentials, voltages and signals against the attributes of the objects. Checking changes
/// nothing. A format that stores no attributes (EWF) answers with the hint instead.
pub fn check_attributes_cmd(w: &mut Workspace) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let found = match w.doc.run_group(Group::Attributes) {
        Ok(r) => r.findings,
        Err(e) => return out(w, false, e, vec![]),
    };
    if found.is_empty() {
        return out(w, true, "Attribute geprüft: keine Befunde.", vec![]);
    }
    let first: Vec<&str> = found.iter().take(3).map(|f| f.text.as_str()).collect();
    out(w, true, format!("Attribute geprüft: {} Befunde: {}", found.len(), first.join("; ")), vec![])
}
