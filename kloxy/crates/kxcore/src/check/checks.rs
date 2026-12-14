//! Checks: designation letters by profile, channel texts of the I/O boxes and the pipe network of the principle sheets.
//! The domain logic is in `kxewf::session::{designation, chantext}` and `kxsdk::principle::graph`. Checking changes
//! nothing; only switching and correcting are one undo step each. Corrections go by the number of the check (`gen` must still match: when the
//! schema changed meanwhile, nothing changes and the UI checks again).

use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace, PROPOSAL_OPEN};
use kxewf::library::SymbolFile;
use kxewf::session::chantext::ChanKind;
use kxewf::session::designation::{check_register, Profile};
use kxewf::session::nets::Severity;
use kxmodel::edit::{Edit, EditError, Schematic};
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

pub(crate) fn sev(s: Severity) -> &'static str {
    match s {
        Severity::Error => "fehler",
        Severity::Warning => "warnung",
        Severity::Info => "hinweis",
    }
}

pub(crate) fn find_symbol(libs: &[kxewf::library::Library], id: &str) -> Option<SymbolFile> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    libs.iter().find_map(|l| l.find(id)).and_then(|p| SymbolFile::load(&p).ok())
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
    pub gen: u64,
}

fn find_profile(id: &str) -> Option<Profile> {
    let id = id.trim();
    Profile::ALL.into_iter().find(|p| p.id() == id || p.name().eq_ignore_ascii_case(id))
}

impl Document {
    /// The letter profile the tags of the project follow (an id of `Profile`).
    pub fn tag_profile(&self) -> String {
        let id = match (&self.session, &self.kloxy) {
            (None, Some(k)) => k.tag_profile().to_string(),
            _ => self.project_settings().tag_profile,
        };
        if id.is_empty() {
            Profile::default().id().to_string()
        } else {
            id
        }
    }

    /// Remembers the letter profile in the project: on EWF in the session and the sidecar, on kloxy in the project file
    /// (which is part of the undo step of the edit it is called in).
    fn remember_tag_profile(&mut self, id: &str) -> Result<(), String> {
        if let Some(k) = self.kloxy.as_mut().filter(|_| self.session.is_none()) {
            k.set_tag_profile(id);
            return Ok(());
        }
        if let Some(s) = self.session.as_mut() {
            s.tag_profile = Profile::from_id(id);
        }
        if let Some(kp) = self.ensure_kp() {
            kp.tag_profile = id.to_string();
        }
        crate::docs::projdata::sidecar_save(self)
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
            return out(self, false, "Kennbuchstaben gibt es nur in Projekten (.ewf).", vec![]);
        }
        if self.doc.proposal.is_open() {
            return out(self, false, PROPOSAL_OPEN, vec![]);
        }
        let n_issues = check_register(&self.doc.devices(), prof).len();
        if n_issues == 0 {
            let r = self.remember_profile_alone(prof);
            return out(self, r.is_ok(), format!("Alle Kennzeichen entsprechen schon dem Profil {}.{}", prof.name(), r.err().map(|e| format!(" {e}")).unwrap_or_default()), vec![]);
        }
        let per_plant = self.doc.tags_per_plant();
        let Some(page) = self.doc.page_nums().first().copied() else { return out(self, false, "Kein Schema geöffnet.", vec![]) };
        let done = if self.doc.session.is_none() {
            self.doc.edit_kloxy(page, false, |k| {
                let n = kxsdk::plant::designation::apply_profile(k, prof, per_plant)?;
                k.set_tag_profile(prof.id());
                Ok(n)
            })
        } else {
            self.doc.edit(page, |s| kxsdk::plant::designation::apply_profile(s, prof, per_plant))
        };
        match done {
            Ok(e) => {
                let note = if self.doc.session.is_some() {
                    self.doc.mark_side();
                    self.doc.remember_tag_profile(prof.id()).err().map(|e| format!(" Profil im Projekt nicht gemerkt: {e}")).unwrap_or_default()
                } else {
                    String::new()
                };
                self.doc.touch_all();
                let ch = self.doc.page_nums();
                out(self, true, format!("{} Kennzeichen auf {} umgestellt. Mit Speichern ins Schema schreiben.{note}", e.value, prof.name()), ch)
            }
            Err(e) => out(self, false, format!("Umstellen fehlgeschlagen: {e}"), vec![]),
        }
    }

    /// Sets the profile of a project whose tags already follow it. The change of the profile alone is a step on kloxy
    /// (it is part of the project file) and none on EWF (the sidecar has no history).
    fn remember_profile_alone(&mut self, prof: Profile) -> Result<(), String> {
        if self.doc.tag_profile() == prof.id() {
            return Ok(());
        }
        if self.doc.session.is_none() {
            let page = self.doc.page_nums().first().copied().ok_or("Kein Schema geöffnet.")?;
            return self.doc.edit_kloxy(page, false, |k| Ok(k.set_tag_profile(prof.id()))).map(|_| ()).map_err(|e| e.to_string());
        }
        self.doc.remember_tag_profile(prof.id())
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
        return out(w, false, "Kennbuchstaben gibt es nur in Projekten (.ewf).", vec![]);
    }
    let name = find_profile(&r.profile).map(|p| p.name()).unwrap_or("");
    if r.issues.is_empty() {
        return out(w, true, format!("Alle Kennzeichen entsprechen dem Profil {name}."), vec![]);
    }
    let sample: Vec<String> = r.issues.iter().take(6).map(|i| format!("{} → {}", i.tag, i.expected)).collect();
    out(w, true, format!("{} Kennzeichen weichen vom Profil {name} ab: {}{}", r.issues.len(), sample.join(", "), if r.issues.len() > 6 { " …" } else { "" }), vec![])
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

fn chan_label(k: &ChanKind) -> &'static str {
    match k {
        ChanKind::WrongDevice => "Falsches Gerät",
        ChanKind::Duplicate => "Doppelt",
        ChanKind::NoDevice => "Kein Gerät",
        ChanKind::CodeMismatch => "Kürzel passt nicht",
        ChanKind::DeviceWithoutAks => "Gerät ohne AKS",
        ChanKind::Missing => "Text fehlt",
    }
}

/// Sets the text of one repair. The data point text of a PLC channel is a numbered text of its placement (a kloxy store keeps
/// it in the register as well); any other text is set as it is.
fn set_repaired_text(s: &mut dyn Schematic, channels: &std::collections::HashMap<kxmodel::PlacementId, Option<String>>, fix: &kxewf::session::chantext::TextFix) -> Result<(), EditError> {
    let sheet = s.open_sheet(fix.page).ok_or(EditError::Refused(format!("Blatt {} gibt es nicht.", fix.page)))?;
    let m = s.sheet(sheet).ok_or(EditError::NoSheet(sheet))?;
    let numbered = match (m.device_of(fix.obj).and_then(|d| d.placement), m.field_of(fix.obj)) {
        (Some(p), Some(kxmodel::Field::Text(n))) if channels.contains_key(&p) => Some(*n),
        _ => None,
    };
    match numbered {
        Some(number) => s.apply(&Edit::SetNumberedText { sheet, device: fix.obj, number, text: fix.text.clone() }).map(|_| ()),
        None => kxsdk::ops::set_text(s, fix.page, fix.obj, &fix.text),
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
            use kxsdk::principle::xrefs::XrefFix;
            let Some(fix) = xf.get(i - base).and_then(|f| f.fix.clone()) else { return out(self, false, "Dieser Befund lässt sich nicht automatisch korrigieren.", vec![]) };
            return match fix {
                XrefFix::Link { page, sym, ken } => crate::plant::principle_marks::link_at(self, page, sym, Some(ken)),
                XrefFix::SetText { page, obj, text } => {
                    self.doc.checkpoint();
                    if let Err(e) = kxsdk::ops::set_text(self.doc.session.as_mut().expect("Schema offen"), page, obj, &text) {
                        self.doc.drop_checkpoint();
                        return out(self, false, e.to_string(), vec![]);
                    }
                    self.doc.touch(page);
                    out(self, true, "Verweis zurückgesetzt.", vec![page])
                }
                XrefFix::Delete { page, obj } => {
                    self.doc.checkpoint();
                    if let Err(e) = kxsdk::ops::delete(self.doc.session.as_mut().expect("Schema offen"), page, &[obj]) {
                        self.doc.drop_checkpoint();
                        return out(self, false, e.to_string(), vec![]);
                    }
                    self.doc.touch(page);
                    out(self, true, "Verweistext gelöscht.", vec![page])
                }
            };
        }
        let fixes: Vec<kxewf::session::chantext::TextFix> = match idx {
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
        let r = self.chan_report()?;
        let mut items = r
            .findings
            .iter()
            .enumerate()
            .map(|(i, f)| Finding {
                idx: i,
                rule: chan_label(&f.kind).to_string(),
                severity: sev(f.severity),
                page: f.page,
                objs: f.objs.clone(),
                at: f.at,
                text: f.text.clone(),
                fix: f.fix.as_ref().map(|x| x.0.clone()),
            })
            .collect::<Vec<_>>();
        let base = items.len();
        for (i, f) in self.xref_findings(&r).into_iter().enumerate() {
            use kxsdk::principle::xrefs::{XrefFix, XrefKind};
            let (rule, severity) = match f.kind {
                XrefKind::TypedOver => ("Verweis geändert", "warnung"),
                XrefKind::Orphan => ("Verweis ohne Gegenstück", "warnung"),
                XrefKind::DeviceGone => ("Verknüpftes Gerät fehlt", "fehler"),
                XrefKind::Suggest => ("Verknüpfung vorgeschlagen", "hinweis"),
            };
            let fix = f.fix.as_ref().map(|x| match x {
                XrefFix::SetText { .. } => "Verweis zurücksetzen".to_string(),
                XrefFix::Delete { .. } => "Verweistext löschen".to_string(),
                XrefFix::Link { .. } => "Verknüpfen".to_string(),
            });
            items.push(Finding { idx: base + i, rule: rule.into(), severity, page: f.page, objs: f.objs, at: f.at, text: f.text, fix });
        }
        let note = if r.tokens.is_empty() && items.is_empty() { "Keine E/A-Boxen (Kanäle) und keine Verweise ins Prinzipschema.".to_string() } else { String::new() };
        Ok(Findings { gen: self.gen, items, note })
    }

    /// Checks the pipe network of all principle sheets: open ports, media, match with the plant model.
    /// Media and the connection table come from the company folder.
    pub fn pipe_check(&mut self) -> Result<Findings, String> {
        use kxsdk::principle::media::MediaTable;
        use kxsdk::principle::ports::PortTable;
        let company = crate::docs::projdata::company_dir();
        let table = MediaTable::load(&company);
        let ports = PortTable::load(&company.join("Symbole"));
        let libs = self.book.libraries().to_vec();
        let find = |id: &str| find_symbol(&libs, id);
        let plant = self.kp.as_ref().map(|k| k.plant.clone());
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        let pages = self.principle_pages();
        let devs = self.devices();
        let mut items: Vec<Finding> = Vec::new();
        for page in &pages {
            let Some(sheet) = self.model(*page) else { continue };
            let g = kxsdk::principle::graph::build_from(*page, &sheet, &devs, &self.appearances(*page), &table, &ports, &find);
            let model = plant.as_ref().map(|p| kxsdk::principle::graph::check_model(&g, p)).unwrap_or_default();
            for f in g.findings.into_iter().chain(model) {
                items.push(Finding { idx: items.len(), rule: "Rohrnetz".into(), severity: sev(f.severity), page: *page, objs: f.objs, at: f.at, text: f.text, fix: None });
            }
        }
        let note = if pages.is_empty() { "Kein Prinzipblatt im Schema.".to_string() } else { String::new() };
        Ok(Findings { gen: self.gen, items, note })
    }

    /// The wiring rules over all sheets: connections of the devices against what their types say.
    fn wiring_check(&self) -> Vec<kxsdk::rules::wiring::WiringFinding> {
        if !self.has_project() {
            return vec![];
        }
        let devs = self.devices();
        let facts = crate::commands::devices::facts_of(self.kp.as_ref(), &devs);
        if facts.is_empty() {
            return vec![];
        }
        let models = self.sheet_models();
        let views: Vec<kxsdk::checks::attributes::SheetView> = models.iter().map(|(id, page, sheet)| kxsdk::checks::attributes::SheetView { id: *id, page: *page, sheet }).collect();
        let report = kxsdk::checks::attributes::check(&views, &devs);
        kxsdk::rules::wiring::check(&views, &devs, &report, &facts)
    }

    /// The symbols of the placements `views` on `page`.
    fn symbols_of_views(&self, page: i64, views: &[kxmodel::PlacementId]) -> Vec<kxmodel::ElementId> {
        self.model(page).map(|m| m.devices.iter().filter(|d| d.placement.is_some_and(|p| views.contains(&p))).map(|d| d.symbol).collect()).unwrap_or_default()
    }

    /// Checks the devices of the project: a connection shown on two views, a part symbol that belongs to no device, and
    /// the wiring rules.
    pub fn device_check(&mut self) -> Result<Findings, String> {
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        if !self.has_project() {
            return Ok(Findings { gen: self.gen, items: vec![], note: "Geräte gibt es nur in Projekten.".into() });
        }
        let wiring = self.wiring_check();
        let devs = self.devices();
        let found = kxsdk::devices::findings(&devs);
        let mut items = Vec::with_capacity(found.len());
        for f in found {
            let (rule, views, text) = match &f {
                kxsdk::devices::DeviceFinding::ShownTwice { device, name, views } => {
                    let tag = devs.device(*device).map(|d| d.tag.trim().trim_start_matches('-').to_string()).unwrap_or_default();
                    let pages: Vec<String> = views.iter().filter_map(|v| devs.placement(*v)).map(|p| p.page.to_string()).collect();
                    ("Anschluss doppelt", views.clone(), format!("-{tag}: Anschluss {name} ist {}-mal gezeichnet (Blatt {}).", views.len(), pages.join(", ")))
                }
                kxsdk::devices::DeviceFinding::Loose { view } => {
                    let pins: Vec<&str> = devs.placement(*view).map(|p| p.pins.iter().map(String::as_str).filter(|n| !n.trim().is_empty()).collect()).unwrap_or_default();
                    let what = if pins.is_empty() { String::new() } else { format!(" ({})", pins.join(", ")) };
                    ("Teilsymbol lose", vec![*view], format!("Teilsymbol{what} gehört zu keinem Gerät: mit einem Gerät verknüpfen."))
                }
            };
            let page = views.first().and_then(|v| devs.placement(*v)).map(|p| p.page).unwrap_or(0);
            let objs = self.symbols_of_views(page, &views);
            items.push(Finding { idx: items.len(), rule: rule.into(), severity: "warnung", page, objs, at: None, text, fix: None });
        }
        for f in wiring {
            let page = f.objs.first().map(|o| o.page).unwrap_or(0);
            let objs = f.objs.iter().filter(|o| o.page == page).map(|o| o.id).collect();
            let severity = if f.severity == kxewf::session::nets::Severity::Error { "fehler" } else { "warnung" };
            items.push(Finding { idx: items.len(), rule: f.rule.label().into(), severity, page, objs, at: None, text: f.text, fix: None });
        }
        // cards in slots: the first device named is where the finding shows
        if let Some(kp) = self.kp.as_ref() {
            for f in crate::commands::devices::seat_findings(&kp.seats, &devs) {
                let view = f.devices.first().and_then(|d| devs.placements_of(*d).min_by_key(|p| (p.role != kxmodel::Role::Main, p.id))).map(|p| (p.page, p.id));
                let Some((page, view)) = view else { continue };
                let objs = self.symbols_of_views(page, &[view]);
                items.push(Finding { idx: items.len(), rule: "Steckplatz".into(), severity: "fehler", page, objs, at: None, text: f.text, fix: None });
            }
        }
        // what the EWF project of a twin would not keep, to select it on its sheet
        if self.twin.is_some() {
            for l in self.twin_losses()?.entries {
                let rule = match l.kind {
                    kxadapter::ewf::LossKind::Attribute => "Nur in kloxy",
                    kxadapter::ewf::LossKind::Differs => "Anders im EWF-Projekt",
                    kxadapter::ewf::LossKind::Refused => "Vom EWF-Projekt abgelehnt",
                };
                items.push(Finding { idx: items.len(), rule: rule.into(), severity: "hinweis", page: l.sheet.unwrap_or(0), objs: l.element.into_iter().collect(), at: None, text: l.text, fix: None });
            }
        }
        Ok(Findings { gen: self.gen, items, note: String::new() })
    }

    /// Frames of the symbols on `page` that belong to no device, for the `?` on the sheet.
    pub fn loose_marks(&mut self, page: i64) -> Vec<[f64; 4]> {
        if !self.has_project() {
            return vec![];
        }
        let views = kxsdk::devices::loose_on(&self.devices(), page);
        if views.is_empty() {
            return vec![];
        }
        let Some(m) = self.model(page) else { return vec![] };
        m.devices.iter().filter(|d| d.placement.is_some_and(|p| views.contains(&p))).filter_map(|d| m.extent(d.symbol)).collect()
    }

    /// Findings of the references principle ↔ electrical (`kxsdk::principle::xrefs`), empty without principle labels.
    fn xref_findings(&mut self, chan: &kxewf::session::chantext::ChanReport) -> Vec<kxsdk::principle::xrefs::XrefFinding> {
        let Some(s) = self.session.as_ref() else { return self.kloxy_xref_findings() };
        let none = kxsdk::project::sidecar::KProject::default();
        let kp = self.kp.as_ref().unwrap_or(&none);
        if kp.plant.princ_labels.is_empty() && kxsdk::project::sheetkind::principle_pages(s).is_empty() {
            return vec![];
        }
        let arts = kxdocs::articles::articles_data(&crate::docs::articles::default_paths());
        let pvals = kxsdk::principle::label::collect_values(s, &kp.plant, chan, &arts, &kp.plant.princ_labels, &[]);
        let ptpls = crate::plant::plantcmd::princ_templates();
        kxsdk::principle::xrefs::findings(s, chan, &kp.plant.princ_labels, &kp.plant.elec_refs, &pvals, &ptpls)
    }

    /// The suggestions to link a principle symbol with a device on a kloxy project. The groups that follow the links are
    /// EWF text groups; a kloxy project has none, so it has the suggestions only, and linking is not offered there.
    fn kloxy_xref_findings(&self) -> Vec<kxsdk::principle::xrefs::XrefFinding> {
        let pages: Vec<(i64, std::sync::Arc<kxmodel::Sheet>, bool)> = self.sheet_models().into_iter().map(|(_, n, m)| (n, m, self.is_principle_sheet(n))).collect();
        let mut found = kxsdk::principle::xrefs::suggestions(&self.devices(), &pages, &[]);
        found.iter_mut().for_each(|f| f.fix = None);
        found
    }

    /// Which tags differ from the profile? Without a profile the project's.
    pub fn designation_check(&self, profile: Option<&str>) -> DesigOut {
        let profiles = Profile::ALL.iter().map(|p| (p.id().to_string(), p.name().to_string())).collect();
        let is_project = self.has_project();
        let current = self.tag_profile();
        let prof = profile.and_then(find_profile).unwrap_or_else(|| Profile::from_id(&current));
        let issues = check_register(&self.devices(), prof).into_iter().map(|i| DesigIssue { ken: i.ken, tag: i.tag, expected: i.expected, page: i.page, sym: i.sym }).collect();
        DesigOut { is_project, profile: prof.id().to_string(), current, profiles, issues, gen: self.gen }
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
    format!("{what}: {} Befunde ({e} Fehler, {w} Warnungen).", f.items.len())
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

/// Answer of `check.attributes` in a project whose format stores no attributes.
pub const ATTRIBUTES_ONLY_IN_KLOXY: &str = "Nur in kloxy-Schemas. Das EWF-Format speichert keine Potentiale und Signale; mit «In kloxy umwandeln» lassen sie sich setzen und prüfen.";

/// `check.attributes`: potentials, voltages and signals against the attributes of the objects. Checking changes
/// nothing. A format that stores no attributes (EWF) answers with the hint instead.
pub fn check_attributes_cmd(w: &mut Workspace) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if !w.doc.stores_attributes() {
        return out(w, false, ATTRIBUTES_ONLY_IN_KLOXY, vec![]);
    }
    let models = w.doc.sheet_models();
    let views: Vec<kxsdk::checks::attributes::SheetView> = models.iter().map(|(id, page, sheet)| kxsdk::checks::attributes::SheetView { id: *id, page: *page, sheet }).collect();
    let report = kxsdk::checks::attributes::check(&views, &w.doc.devices());
    let found = &report.findings;
    if found.is_empty() {
        return out(w, true, "Attribute geprüft: keine Befunde.", vec![]);
    }
    let first: Vec<&str> = found.iter().take(3).map(|f| f.text.as_str()).collect();
    out(w, true, format!("Attribute geprüft: {} Befunde: {}", found.len(), first.join("; ")), vec![])
}
