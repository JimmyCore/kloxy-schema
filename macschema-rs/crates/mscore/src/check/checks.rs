//! Prüfen (Paket D): Kennbuchstaben nach Profil, Kanaltexte der E/A-Boxen und das Rohrnetz der Prinzipblätter.
//! Logik aus `msedit` (panels/designationui.rs, panels/chantextui.rs, panels/checkui.rs); die Fachlogik liegt in
//! `msformat::session::{designation, chantext}` und `msproject::pgraph`. Prüfen ändert nichts; nur das Umstellen und
//! das Korrigieren sind je ein Rückgängig-Schritt. Korrigiert wird nach Nummer der Prüfung (`gen` muss noch stimmen:
//! hat sich das Schema inzwischen geändert, bleibt alles stehen und die Oberfläche prüft erneut).

use crate::commands::CommandOut;
use crate::out::{all_pages, out};
use crate::workspace::Workspace;
use msformat::library::SymbolFile;
use msformat::session::chantext::{AksRule, ChanKind};
use msformat::session::designation::Profile;
use msformat::session::nets::Severity;
use serde::Serialize;

/// Zustand der Prüf- und Simulationsansichten im Kern.
#[derive(Default)]
pub struct CheckRt {
    pub(crate) sim: crate::check::sim::SimRt,
    pub(crate) rev: crate::docs::revview::RevRt,
}

/// Ein Befund einer Prüfung. `idx` ist die Nummer in der Liste (für „Korrigieren“), `fix` die Beschriftung des Knopfs.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Finding {
    pub idx: usize,
    pub rule: String,
    /// "fehler", "warnung" oder "hinweis"
    pub severity: &'static str,
    pub page: i64,
    pub objs: Vec<kxmodel::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    pub fix: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Findings {
    /// Stand des Schemas bei der Prüfung
    pub gen: u64,
    pub items: Vec<Finding>,
    /// Hinweis, wenn nichts zu prüfen war (kein Prinzipblatt, kein Projekt …)
    pub note: String,
}

pub(crate) fn sev(s: Severity) -> &'static str {
    match s {
        Severity::Error => "fehler",
        Severity::Warning => "warnung",
        Severity::Info => "hinweis",
    }
}

pub(crate) fn find_symbol(libs: &[msformat::library::Library], id: &str) -> Option<SymbolFile> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    libs.iter().find_map(|l| l.find(id)).and_then(|p| SymbolFile::load(&p).ok())
}

// ------------------------------------------------------------------ Kennbuchstaben

#[derive(Serialize, Clone, Debug)]
pub struct DesigIssue {
    pub ken: i64,
    pub tag: String,
    pub expected: String,
    pub page: i64,
    pub sym: i64,
}

#[derive(Serialize, Clone, Debug)]
pub struct DesigOut {
    pub is_project: bool,
    /// das geprüfte Profil
    pub profile: String,
    /// das Profil des Projekts (Einstellungen)
    pub current: String,
    pub profiles: Vec<(String, String)>,
    pub issues: Vec<DesigIssue>,
    pub gen: u64,
}

fn find_profile(id: &str) -> Option<Profile> {
    let id = id.trim();
    Profile::ALL.into_iter().find(|p| p.id() == id || p.name().eq_ignore_ascii_case(id))
}

impl Workspace {
    /// Welche Kennzeichen weichen vom Profil ab? Ohne Profil das des Projekts.
    pub fn designation_check(&self, profile: Option<&str>) -> DesigOut {
        let profiles = Profile::ALL.iter().map(|p| (p.id().to_string(), p.name().to_string())).collect();
        let is_project = self.session.as_ref().map(|s| s.project().is_some()).unwrap_or(false);
        let current = Some(self.project_settings().tag_profile).filter(|t| !t.is_empty()).unwrap_or_else(|| Profile::default().id().to_string());
        let prof = profile.and_then(find_profile).unwrap_or_else(|| Profile::from_id(&current));
        let issues = self
            .session
            .as_ref()
            .map(|s| s.check_designations(prof).into_iter().map(|i| DesigIssue { ken: i.ken, tag: i.tag, expected: i.expected, page: i.page, sym: i.sym }).collect())
            .unwrap_or_default();
        DesigOut { is_project, profile: prof.id().to_string(), current, profiles, issues, gen: self.gen }
    }

    /// Kennbuchstaben aller Geräte auf das Profil umstellen und je Buchstabe neu nummerieren; merkt das Profil im
    /// Projekt. Ein Rückgängig-Schritt; nichts abzustellen heisst kein Schritt.
    pub fn designation_apply(&mut self, profile: &str) -> CommandOut {
        let Some(prof) = find_profile(profile) else {
            return out(self, false, format!("Profil „{}“ gibt es nicht. Möglich: {}.", profile.trim(), Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>().join(", ")), vec![]);
        };
        let Some(s) = self.session.as_ref() else { return out(self, false, "Kein Schema geöffnet.", vec![]) };
        if s.project().is_none() {
            return out(self, false, "Kennbuchstaben gibt es nur in Projekten (.ewf).", vec![]);
        }
        if self.proposal_open() {
            return out(self, false, "Erst den Vorschlag der KI übernehmen oder verwerfen.", vec![]);
        }
        let n_issues = s.check_designations(prof).len();
        if n_issues == 0 {
            let r = self.project_settings_set(&[("profil".to_string(), prof.id().to_string())]);
            return out(self, r.ok, format!("Alle Kennzeichen entsprechen schon dem Profil {}.{}", prof.name(), if r.ok { String::new() } else { format!(" {}", r.message) }), vec![]);
        }
        self.checkpoint();
        self.mark_side();
        match self.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft").apply_designation_profile(prof) {
            Ok(n) => {
                self.touch_all();
                let note = {
                    let r = self.project_settings_set(&[("profil".to_string(), prof.id().to_string())]);
                    if r.ok {
                        String::new()
                    } else {
                        format!(" Profil im Projekt nicht gemerkt: {}", r.message)
                    }
                };
                let ch = all_pages(self);
                out(self, true, format!("{n} Kennzeichen auf {} umgestellt. Mit Speichern ins Schema schreiben.{note}", prof.name()), ch)
            }
            Err(e) => {
                self.rollback();
                out(self, false, format!("Umstellen fehlgeschlagen: {e}"), vec![])
            }
        }
    }
}

/// `check.designations`: ohne Argument die Abweichungen vom Profil des Projekts als Meldung; `profil=81346-2009` prüft
/// gegen ein anderes Profil.
pub fn check_designations_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let id = arg.map(|a| a.trim().trim_start_matches("profil=").trim().to_string()).filter(|a| !a.is_empty());
    if let Some(p) = &id {
        if find_profile(p).is_none() {
            return out(w, false, format!("Profil „{p}“ gibt es nicht. Möglich: {}.", Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>().join(", ")), vec![]);
        }
    }
    let r = w.designation_check(id.as_deref());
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

/// `proj.designations.apply`: Argument das Profil (`din40719`, `81346-2009`, `81346-2020`).
pub fn designations_apply_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let id = arg.map(|a| a.trim().trim_start_matches("profil=").trim().to_string()).unwrap_or_default();
    if id.is_empty() {
        return out(w, false, format!("Kein Profil angegeben. Möglich: {}.", Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>().join(", ")), vec![]);
    }
    w.designation_apply(&id)
}

// ------------------------------------------------------------------ Kanaltexte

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

impl Workspace {
    fn chan_report(&mut self) -> Result<msformat::session::chantext::ChanReport, String> {
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        let pot = s.potentials().map_err(|e| format!("Potentiale konnten nicht berechnet werden: {e}"))?;
        Ok(s.channel_report_with(&pot, &AksRule::default()))
    }

    /// Befunde der Verweise Prinzip ↔ Elektro (`msproject::xrefs`), leer ohne Prinzip-Beschriftungen.
    fn xref_findings(&mut self, chan: &msformat::session::chantext::ChanReport) -> Vec<msproject::xrefs::XrefFinding> {
        let (Some(s), Some(kp)) = (self.session.as_ref(), self.kp.as_ref()) else { return vec![] };
        if kp.plant.princ_labels.is_empty() && msproject::sheetkind::principle_pages(s).is_empty() {
            return vec![];
        }
        let arts = crate::docs::articles::articles_data(&Default::default());
        let pvals = msproject::princlabel::collect_values(s, &kp.plant, chan, &arts, &kp.plant.princ_labels, &[]);
        let ptpls = crate::plant::plantcmd::princ_templates();
        msproject::xrefs::findings(s, chan, &kp.plant.princ_labels, &kp.plant.elec_refs, &pvals, &ptpls)
    }

    /// Kanaltexte der E/A-Boxen prüfen (Datenpunkt-Text gegen das angeschlossene Gerät), dazu die Verweise Prinzip ↔ Elektro.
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
                objs: self.ids_at(f.page, &f.objs),
                at: f.at,
                text: f.text.clone(),
                fix: f.fix.as_ref().map(|x| x.0.clone()),
            })
            .collect::<Vec<_>>();
        let base = items.len();
        for (i, f) in self.xref_findings(&r).into_iter().enumerate() {
            use msproject::xrefs::{XrefFix, XrefKind};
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

    /// Kanaltexte korrigieren: ein Befund (`idx`) oder alle mit Korrektur. Ein Rückgängig-Schritt.
    pub fn chan_fix(&mut self, gen: u64, idx: Option<usize>) -> CommandOut {
        if self.session.is_none() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.proposal_open() {
            return out(self, false, "Erst den Vorschlag der KI übernehmen oder verwerfen.", vec![]);
        }
        if gen != self.gen {
            return out(self, false, "Das Schema wurde seither geändert: erst erneut prüfen.", vec![]);
        }
        let r = match self.chan_report() {
            Ok(r) => r,
            Err(e) => return out(self, false, e, vec![]),
        };
        // Befunde nach den Kanaltexten: Verweise Prinzip ↔ Elektro
        let xf = self.xref_findings(&r);
        let base = r.findings.len();
        if let Some(i) = idx.filter(|i| *i >= base) {
            use msproject::xrefs::XrefFix;
            let Some(fix) = xf.get(i - base).and_then(|f| f.fix.clone()) else { return out(self, false, "Dieser Befund lässt sich nicht automatisch korrigieren.", vec![]) };
            return match fix {
                XrefFix::Link { page, sym, ken } => crate::plant::context::link_at(self, page, sym, Some(ken)),
                XrefFix::SetText { page, obj, text } => {
                    self.checkpoint();
                    self.session.as_mut().expect("Schema offen").set_object_text(page, obj, &text);
                    self.touch(page);
                    out(self, true, "Verweis zurückgesetzt.", vec![page])
                }
                XrefFix::Delete { page, obj } => {
                    self.checkpoint();
                    self.session.as_mut().expect("Schema offen").delete_objects(page, &[obj]);
                    self.touch(page);
                    out(self, true, "Verweistext gelöscht.", vec![page])
                }
            };
        }
        let fixes: Vec<msformat::session::chantext::TextFix> = match idx {
            Some(i) => match r.findings.get(i).and_then(|f| f.fix.as_ref()) {
                Some(f) => f.1.clone(),
                None => return out(self, false, "Dieser Befund lässt sich nicht automatisch korrigieren.", vec![]),
            },
            None => r.findings.iter().filter_map(|f| f.fix.as_ref()).flat_map(|f| f.1.clone()).collect(),
        };
        if fixes.is_empty() {
            return out(self, true, "Kanaltexte: nichts zu korrigieren.", vec![]);
        }
        self.checkpoint();
        let n = self.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft").apply_text_fixes(&fixes);
        if n == 0 {
            self.drop_checkpoint();
            return out(self, true, "Kanaltexte: nichts geändert.", vec![]);
        }
        let mut pages: Vec<i64> = fixes.iter().map(|f| f.page).collect();
        pages.sort();
        pages.dedup();
        for p in &pages {
            self.touch(*p);
        }
        out(self, true, format!("Kanaltexte: {n} Texte korrigiert (ein Rückgängig-Schritt)."), pages)
    }

    // -------------------------------------------------------------- Rohrnetz

    /// Rohrnetz aller Prinzipblätter prüfen: offene Anschlüsse, Medien, Abgleich mit dem Anlagenmodell.
    /// Medien und Anschlusstabelle stammen aus dem Firmenordner.
    pub fn pipe_check(&mut self) -> Result<Findings, String> {
        use msproject::media::MediaTable;
        use msproject::ports::PortTable;
        let company = crate::docs::projdata::company_dir();
        let table = MediaTable::load(&company);
        let ports = PortTable::load(&company.join("Symbole"));
        let libs = self.book.libraries().to_vec();
        let find = |id: &str| find_symbol(&libs, id);
        let plant = self.kp.as_ref().map(|k| k.plant.clone());
        let Some(s) = self.session.as_ref() else { return Err("Kein Schema geöffnet.".into()) };
        let pages = msproject::sheetkind::principle_pages(s);
        let mut items: Vec<Finding> = Vec::new();
        for page in &pages {
            let g = msproject::pgraph::build(s, *page, &table, &ports, &find);
            let model = plant.as_ref().map(|p| msproject::pgraph::check_model(&g, p)).unwrap_or_default();
            for f in g.findings.into_iter().chain(model) {
                items.push(Finding { idx: items.len(), rule: "Rohrnetz".into(), severity: sev(f.severity), page: *page, objs: self.ids_at(*page, &f.objs), at: f.at, text: f.text, fix: None });
            }
        }
        let note = if pages.is_empty() { "Kein Prinzipblatt im Schema.".to_string() } else { String::new() };
        Ok(Findings { gen: self.gen, items, note })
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

/// `check.texts`: Kanaltexte prüfen; Argument `korrigieren` korrigiert alle Befunde mit Korrektur.
pub fn check_texts_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if arg.map(|a| a.trim().eq_ignore_ascii_case("korrigieren")).unwrap_or(false) {
        let gen = w.gen;
        return w.chan_fix(gen, None);
    }
    match w.chan_check() {
        Ok(f) => out(w, true, findings_msg("Kanaltexte", &f), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `check.pipes`: Rohrnetz der Prinzipblätter prüfen.
pub fn check_pipes_cmd(w: &mut Workspace) -> CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    match w.pipe_check() {
        Ok(f) => out(w, true, findings_msg("Rohrnetz", &f), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}
