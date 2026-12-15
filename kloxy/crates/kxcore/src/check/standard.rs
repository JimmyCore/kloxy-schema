//! Company standard: check the schematic against the company rules, correct findings one by one or all, edit the
//! rules. The domain logic is in `kxsdk::standard::drawing`.
//! The standard is in the company folder (`<company>/Standard/standard.json`, see `projdata::company_dir`). Checking
//! only reads (and notes the checked version in the project: `<Name>.kx/standard.json`); correcting is one undo
//! step; findings are addressed by the number of the check (`gen` must still match).

use crate::check::catalogue::Run;
use crate::check::checks::{find_symbol, Finding};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace, PROPOSAL_OPEN};
use kxewf::library::SymbolFile;
use kxewf::session::designation::check_register;
use kxsdk::standard::drawing::{self, PageInput, ProjectStamp, Standard, StdFinding, StdFix, StdRule, TEXT_KINDS};
use serde::Serialize;
use std::collections::HashMap;

/// State of the standard for the UI.
#[derive(Serialize, Clone, Debug, Default)]
pub struct StdInfo {
    pub exists: bool,
    pub dir: String,
    pub name: String,
    pub version: u32,
    /// version this project was last checked with (0 = never)
    pub checked_with: u32,
    /// names of the rules that are switched on
    pub rules: Vec<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct StdRun {
    pub info: StdInfo,
    pub gen: u64,
    pub findings: Vec<Finding>,
    /// findings with a correction in the block "correct all" (without designation letters)
    pub fixable: usize,
    /// number of findings per rule
    pub by_rule: Vec<(String, usize)>,
}

/// The standard for editing: the rules themselves and what the UI needs for the labels.
#[derive(Serialize, Clone, Debug)]
pub struct StdEdit {
    pub exists: bool,
    pub dir: String,
    pub standard: Standard,
    /// (text kind, display name)
    pub text_kinds: Vec<(String, String)>,
    /// (profile id, name)
    pub profiles: Vec<(String, String)>,
}

fn rule_names(s: &Standard) -> Vec<String> {
    [
        (s.check_texts, StdRule::Text),
        (s.check_wires, StdRule::Wire),
        (s.check_grid, StdRule::Grid),
        (s.check_terminals, StdRule::Terminal),
        (s.check_bands, StdRule::Band),
        (s.check_symbols && !s.symbol_map.is_empty(), StdRule::Symbol),
        (s.check_tags, StdRule::Tag),
    ]
    .iter()
    .filter(|r| r.0)
    .map(|r| r.1.name().to_string())
    .collect()
}

fn fix_label(f: &StdFix) -> &'static str {
    if matches!(f, StdFix::TagProfile(_)) {
        "Umstellen …"
    } else {
        "Korrigieren"
    }
}

/// The finding of the catalogue for a deviation from the standard.
fn std_finding(f: &StdFinding) -> kxmodel::norm::Finding {
    let found = kxmodel::norm::Finding::new(f.rule.rule(), f.page, f.objs.clone(), f.at, f.text.clone());
    match &f.fix {
        Some(x) => found.with_fix(fix_label(x)),
        None => found,
    }
}

impl Workspace {
    /// Corrects findings: one (`idx`) or all except the designation letters. One undo step.
    pub fn std_fix(&mut self, gen: u64, idx: Option<usize>) -> CommandOut {
        if !self.doc.is_open() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.doc.proposal.is_open() {
            return out(self, false, PROPOSAL_OPEN, vec![]);
        }
        if gen != self.doc.gen {
            return out(self, false, "Das Schema wurde seither geändert: erst erneut prüfen.", vec![]);
        }
        let Some(std) = self.doc.std_load() else { return out(self, false, "Kein Firmenstandard: Regeln im Fenster „Firmenstandard“ anlegen.", vec![]) };
        let found = match self.doc.std_findings(&std) {
            Ok(f) => f,
            Err(e) => return out(self, false, e, vec![]),
        };
        let fixes: Vec<StdFix> = match idx {
            Some(i) => match found.get(i).and_then(|f| f.fix.clone()) {
                Some(f) => vec![f],
                None => return out(self, false, "Dieser Befund lässt sich nicht automatisch korrigieren.", vec![]),
            },
            None => found.iter().filter_map(|f| f.fix.clone()).filter(|f| !matches!(f, StdFix::TagProfile(_))).collect(),
        };
        if fixes.is_empty() {
            return out(self, true, "Standard: nichts zu korrigieren.", vec![]);
        }
        let syms = self.doc.std_symbols(&std);
        let ewf = self.doc.session.is_some();
        let r = if ewf {
            self.doc.checkpoint();
            let r = drawing::apply_fixes_with(self.doc.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"), &fixes, true, &|id| syms.get(id.trim()).cloned())
                .map_err(|e| e.to_string());
            if matches!(r, Ok((0, _))) {
                self.doc.drop_checkpoint();
            }
            r
        } else {
            // a kloxy project has no symbol style to correct: looks, moves and the designation letters, one undo step
            let page = self.doc.page_nums().first().copied().unwrap_or(0);
            let per_plant = self.doc.tags_per_plant();
            let profile = fixes.iter().find_map(|f| if let StdFix::TagProfile(p) = f { Some(p.clone()) } else { None });
            self.doc
                .edit_kloxy(page, false, |k| {
                    let mut n = drawing::apply_looks_and_moves(k, &fixes, true);
                    if let Some(id) = &profile {
                        let prof = kxewf::session::designation::Profile::from_id(id);
                        n += kxsdk::plant::designation::apply_profile(k, prof, per_plant)?;
                        k.set_tag_profile(prof.id());
                    }
                    Ok(n)
                })
                .map(|done| (done.value, Vec::new()))
                .map_err(|e| e.to_string())
        };
        match r {
            Ok((0, errors)) => {
                let more = if errors.is_empty() { String::new() } else { format!(" Nicht getauscht: {}", errors.join("; ")) };
                out(self, true, format!("Standard: nichts geändert.{more}"), vec![])
            }
            Ok((n, errors)) => {
                self.view.clear_selection();
                self.doc.touch_all();
                let what = if idx.is_some() { "Befund korrigiert" } else { "Standard angewendet" };
                let more = if errors.is_empty() { String::new() } else { format!(" Nicht getauscht: {}", errors.join("; ")) };
                let ch = self.doc.page_nums();
                out(self, true, format!("{what}: {n} Änderungen (ein Rückgängig-Schritt).{more}"), ch)
            }
            Err(e) => {
                if ewf {
                    self.rollback();
                }
                out(self, false, format!("Korrektur nicht möglich: {e}"), vec![])
            }
        }
    }
}

impl Document {
    /// State of the standard (and what this project was last checked with).
    pub fn std_info(&self) -> StdInfo {
        let dir = crate::docs::projdata::company_dir();
        let checked_with = self.std_stamp_path().map(|p| ProjectStamp::load(&p).checked).unwrap_or(0);
        match crate::base::settings::company::standard_if_any() {
            Some(s) => StdInfo { exists: true, dir: drawing::standard_dir(&dir).display().to_string(), name: s.name.clone(), version: s.version, checked_with, rules: rule_names(&s) },
            None => StdInfo { exists: false, dir: drawing::standard_dir(&dir).display().to_string(), checked_with, ..Default::default() },
        }
    }

    /// The findings of the standard over all sheets. The style of symbols is checked on EWF only.
    pub(crate) fn std_findings(&mut self, std: &Standard) -> Result<Vec<StdFinding>, String> {
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        let syms = self.std_symbols(std);
        if let Some(s) = self.session.as_mut() {
            for (n, _) in s.page_list() {
                s.ensure_loaded(n).map_err(|e| format!("Blatt {n}: {e}"))?;
            }
        }
        let sheets: Vec<(i64, std::sync::Arc<kxmodel::Sheet>, std::collections::HashMap<kxmodel::ElementId, kxmodel::edit::Appearance>)> =
            self.page_nums().into_iter().filter_map(|n| Some((n, self.model(n)?, self.appearances(n)))).collect();
        let pages: Vec<PageInput> = sheets
            .iter()
            .map(|(n, m, looks)| PageInput { page: *n, sheet: m, outline: Box::new(|id| looks.get(&id).and_then(|a| a.outline).or_else(|| m.extent(id))), principle: self.is_principle_sheet(*n) })
            .collect();
        let project = self.has_project();
        let issues = if std.check_tags && project { check_register(&self.devices(), std.profile()) } else { vec![] };
        let symbols = |n: i64| match self.session.as_ref().and_then(|s| s.doc(n)) {
            Some(doc) if std.check_symbols && project => drawing::symbol_findings(std, n, doc, &|id| syms.get(id.trim()).cloned()),
            _ => vec![],
        };
        Ok(drawing::check_pages(std, &pages, &self.devices(), &issues, &symbols))
    }

    /// The rules of the company standard over all sheets; none are run without a standard.
    pub(super) fn standard_run(&mut self) -> Result<Run, String> {
        let Some(std) = self.std_load() else { return Ok(Run { gen: self.gen, findings: vec![], note: "Noch kein Firmenstandard im Firmenordner.".into() }) };
        let found = self.std_findings(&std)?;
        Ok(Run { gen: self.gen, findings: found.iter().map(std_finding).collect(), note: String::new() })
    }

    /// Takes the most common text sizes, fonts and line width of the open schematic into the rules (a proposal only,
    /// saved with `std_save`).
    pub fn std_learn(&mut self, base: Standard) -> Result<Standard, String> {
        let Some(s) = self.session.as_mut() else {
            if !self.is_open() {
                return Err("Kein Schema geöffnet.".into());
            }
            let sheets: Vec<_> = self.page_nums().into_iter().filter_map(|n| Some((self.model(n)?, self.is_principle_sheet(n)))).collect();
            return Ok(drawing::learn_models(&base, &sheets));
        };
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).map_err(|e| format!("Blatt {n}: {e}"))?;
        }
        Ok(drawing::learn(&base, s))
    }

    /// The new symbols of the mapping, loaded once (for `check_with` and `apply_fixes_with`).
    fn std_symbols(&self, std: &Standard) -> HashMap<String, SymbolFile> {
        let libs = self.book.libraries();
        std.symbol_map.iter().filter_map(|m| find_symbol(libs, &m.to).map(|s| (m.to.trim().to_string(), s))).collect()
    }

    fn std_stamp_path(&self) -> Option<std::path::PathBuf> {
        let schema = match &self.session {
            Some(s) => kxsdk::project::sidecar::schema_path(s),
            None => self.project_path().cloned(),
        };
        schema.map(|p| drawing::project_stamp_path(&p))
    }

    /// The saved standard (the default without a file) with the labels for editing.
    pub fn std_get(&self) -> StdEdit {
        let dir = crate::docs::projdata::company_dir();
        let loaded = crate::base::settings::company::standard_if_any();
        StdEdit {
            exists: loaded.is_some(),
            dir: drawing::standard_dir(&dir).display().to_string(),
            standard: loaded.unwrap_or_default(),
            text_kinds: TEXT_KINDS.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect(),
            profiles: kxewf::session::designation::Profile::ALL.iter().map(|p| (p.id().to_string(), p.name().to_string())).collect(),
        }
    }

    /// The company standard from the company folder; `None` when none is set up. Also for the AI (tools, check gate).
    pub(crate) fn std_load(&self) -> Option<Standard> {
        crate::base::settings::company::standard_if_any()
    }

    /// Checks the schematic against the company standard; notes the checked version in the project.
    pub fn std_run(&mut self) -> Result<StdRun, String> {
        let Some(std) = self.std_load() else { return Ok(StdRun { info: self.std_info(), gen: self.gen, ..Default::default() }) };
        let found = self.std_findings(&std)?;
        if let Some(path) = self.std_stamp_path() {
            let mut st = ProjectStamp::load(&path);
            if st.checked != std.version {
                st.checked = std.version;
                st.date = kxewf::session::today();
                let _ = st.save(&path);
            }
        }
        let findings: Vec<Finding> = Run { gen: self.gen, findings: found.iter().map(std_finding).collect(), note: String::new() }.listed().items;
        let fixable = found.iter().filter(|f| matches!(f.fix, Some(StdFix::Styles { .. }) | Some(StdFix::Moves { .. }) | Some(StdFix::SymbolStyle { .. }))).count();
        let mut by_rule: Vec<(String, usize)> = Vec::new();
        for r in [StdRule::Text, StdRule::Wire, StdRule::Grid, StdRule::Terminal, StdRule::Band, StdRule::Symbol, StdRule::Tag] {
            let n = found.iter().filter(|x| x.rule == r).count();
            if n > 0 {
                by_rule.push((r.name().to_string(), n));
            }
        }
        Ok(StdRun { info: self.std_info(), gen: self.gen, findings, fixable, by_rule })
    }

    // -------------------------------------------------------------- edit rules

    /// Saves the rules as a new version with a note. `std.version` is the version read when loading: when someone else
    /// saved meanwhile, it is rejected.
    pub fn std_save(&mut self, mut std: Standard, note: &str) -> Result<StdEdit, String> {
        if std.wire_width < 1.0 {
            return Err("Strichstärke mindestens 1 pt – dünnere Linien gelten nicht als Leitung.".into());
        }
        if std.grid <= 0.0 || std.terminal_tolerance <= 0.0 {
            return Err("Raster und Klemmen-Toleranz müssen grösser als 0 sein.".into());
        }
        if std.bands.device <= std.bands.cable {
            return Err("Das Feldgerät muss unter dem Kabel liegen: Geräteabstand grösser als Kabelabstand.".into());
        }
        if std.locks.contains("numbering.terminal_insert") && std.terminal_insert.is_none() {
            return Err("Für die Firmensperre eine Klemmennummerierung wählen.".into());
        }
        std.folders = std.folders.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        std.symbol_map.retain(|m| !m.from.trim().is_empty() && !m.to.trim().is_empty());
        for m in std.symbol_map.iter_mut() {
            m.from = m.from.trim().to_uppercase();
            m.to = m.to.trim().to_uppercase();
        }
        // roles: only known ones, an empty choice = default
        std.symbol_roles = std.symbol_roles.iter().filter(|(k, v)| kxsdk::symbols::roles::def(k).is_some() && !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.trim().to_uppercase())).collect();
        let expected = std.version;
        crate::base::settings::company::save_standard(&mut std, expected, note)?;
        self.book.set_roles(std.symbol_roles.clone());
        self.apply_numbering();
        Ok(self.std_get())
    }
}

/// `check.standard`: without an argument check (message with the number of findings), with `korrigieren` correct all
/// findings (without designation letters).
pub fn check_standard_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let fix = arg.map(|a| a.trim().eq_ignore_ascii_case("korrigieren")).unwrap_or(false);
    let run = match w.doc.std_run() {
        Ok(r) => r,
        Err(e) => return out(w, false, e, vec![]),
    };
    if !run.info.exists {
        return out(w, false, "Noch kein Firmenstandard im Firmenordner.", vec![]);
    }
    if fix {
        return w.std_fix(run.gen, None);
    }
    if run.findings.is_empty() {
        return out(w, true, format!("Standard „{}“ (Version {}): entspricht dem Standard.", run.info.name, run.info.version), vec![]);
    }
    let parts: Vec<String> = run.by_rule.iter().map(|(r, n)| format!("{n} {r}")).collect();
    out(w, true, format!("Standard „{}“ (Version {}): {} Befunde ({}), {} davon korrigierbar.", run.info.name, run.info.version, run.findings.len(), parts.join(", "), run.fixable), vec![])
}
