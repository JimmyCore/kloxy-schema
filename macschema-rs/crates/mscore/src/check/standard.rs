//! Firmenstandard (Paket D): Schema gegen die Firmenregeln prüfen, Befunde einzeln oder alle korrigieren, Regeln
//! bearbeiten. Logik aus `msedit::panels::standardui` ohne Oberfläche; die Fachlogik liegt in `msproject::standard`.
//! Der Standard liegt im Firmenordner (`<Firma>/Standard/standard.json`, siehe `projdata::company_dir`). Geprüft wird
//! nur lesend (und die geprüfte Version wird im Projekt vermerkt: `<Name>.schemagpt/standard.json`); Korrigieren ist ein
//! Rückgängig-Schritt, Befunde werden nach Nummer der Prüfung angesprochen (`gen` muss noch stimmen).

use crate::check::checks::{find_symbol, Finding};
use crate::commands::CommandOut;
use crate::out::{all_pages, out};
use crate::workspace::Workspace;
use msformat::library::SymbolFile;
use msproject::standard::{self, ProjectStamp, Standard, StdFinding, StdFix, StdRule, TEXT_KINDS};
use serde::Serialize;
use std::collections::HashMap;

/// Stand des Standards für die Oberfläche.
#[derive(Serialize, Clone, Debug, Default)]
pub struct StdInfo {
    pub exists: bool,
    pub dir: String,
    pub name: String,
    pub version: u32,
    /// Version, mit der dieses Projekt zuletzt geprüft wurde (0 = nie)
    pub checked_with: u32,
    /// Namen der eingeschalteten Regeln
    pub rules: Vec<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct StdRun {
    pub info: StdInfo,
    pub gen: u64,
    pub findings: Vec<Finding>,
    /// Befunde mit Korrektur im Block „alle korrigieren“ (ohne Kennbuchstaben)
    pub fixable: usize,
    /// Zahl der Befunde je Regel
    pub by_rule: Vec<(String, usize)>,
}

/// Der Standard zum Bearbeiten: die Regeln selbst und was die Oberfläche zum Beschriften braucht.
#[derive(Serialize, Clone, Debug)]
pub struct StdEdit {
    pub exists: bool,
    pub dir: String,
    pub standard: Standard,
    /// (Textart, Anzeigename)
    pub text_kinds: Vec<(String, String)>,
    /// (Profil-Id, Name)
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

fn to_finding(w: &Workspace, i: usize, f: &StdFinding) -> Finding {
    Finding {
        idx: i,
        rule: f.rule.name().to_string(),
        severity: "warnung",
        page: f.page,
        objs: w.ids_at(f.page, &f.objs),
        at: f.at,
        text: f.text.clone(),
        fix: f.fix.as_ref().map(|x| fix_label(x).to_string()),
    }
}

impl Workspace {
    /// Der Firmenstandard aus dem Firmenordner; `None`, wenn keiner eingerichtet ist. Auch für die KI (Werkzeuge, Prüf-Tor).
    pub(crate) fn std_load(&self) -> Option<Standard> {
        Standard::load(&crate::docs::projdata::company_dir())
    }

    /// Die neuen Symbole der Zuordnung, einmal geladen (für `check_with` und `apply_fixes_with`).
    fn std_symbols(&self, std: &Standard) -> HashMap<String, SymbolFile> {
        let libs = self.book.libraries();
        std.symbol_map.iter().filter_map(|m| find_symbol(libs, &m.to).map(|s| (m.to.trim().to_string(), s))).collect()
    }

    fn std_stamp_path(&self) -> Option<std::path::PathBuf> {
        self.session.as_ref().and_then(msproject::kproject::schema_path).map(|p| standard::project_stamp_path(&p))
    }

    /// Stand des Standards (und womit dieses Projekt zuletzt geprüft wurde).
    pub fn std_info(&self) -> StdInfo {
        let dir = crate::docs::projdata::company_dir();
        let checked_with = self.std_stamp_path().map(|p| ProjectStamp::load(&p).checked).unwrap_or(0);
        match Standard::load(&dir) {
            Some(s) => StdInfo { exists: true, dir: standard::standard_dir(&dir).display().to_string(), name: s.name.clone(), version: s.version, checked_with, rules: rule_names(&s) },
            None => StdInfo { exists: false, dir: standard::standard_dir(&dir).display().to_string(), checked_with, ..Default::default() },
        }
    }

    fn std_findings(&mut self, std: &Standard) -> Result<Vec<StdFinding>, String> {
        let syms = self.std_symbols(std);
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).map_err(|e| format!("Blatt {n}: {e}"))?;
        }
        Ok(standard::check_with(std, s, &|id| syms.get(id.trim()).cloned()))
    }

    /// Schema gegen den Firmenstandard prüfen; vermerkt die geprüfte Version im Projekt.
    pub fn std_run(&mut self) -> Result<StdRun, String> {
        let Some(std) = self.std_load() else { return Ok(StdRun { info: self.std_info(), gen: self.gen, ..Default::default() }) };
        let found = self.std_findings(&std)?;
        if let Some(path) = self.std_stamp_path() {
            let mut st = ProjectStamp::load(&path);
            if st.checked != std.version {
                st.checked = std.version;
                st.date = msformat::session::today();
                let _ = st.save(&path);
            }
        }
        let findings: Vec<Finding> = found.iter().enumerate().map(|(i, f)| to_finding(self, i, f)).collect();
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

    /// Befunde korrigieren: einen (`idx`) oder alle ausser den Kennbuchstaben. Ein Rückgängig-Schritt.
    pub fn std_fix(&mut self, gen: u64, idx: Option<usize>) -> CommandOut {
        if self.session.is_none() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.proposal_open() {
            return out(self, false, "Erst den Vorschlag der KI übernehmen oder verwerfen.", vec![]);
        }
        if gen != self.gen {
            return out(self, false, "Das Schema wurde seither geändert: erst erneut prüfen.", vec![]);
        }
        let Some(std) = self.std_load() else { return out(self, false, "Kein Firmenstandard: Regeln im Fenster „Firmenstandard“ anlegen.", vec![]) };
        let found = match self.std_findings(&std) {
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
        let syms = self.std_symbols(&std);
        self.checkpoint();
        let r = standard::apply_fixes_with(self.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"), &fixes, &standard::follow_route, true, &|id| {
            syms.get(id.trim()).cloned()
        });
        match r {
            Ok((0, errors)) => {
                self.drop_checkpoint();
                let more = if errors.is_empty() { String::new() } else { format!(" Nicht getauscht: {}", errors.join("; ")) };
                out(self, true, format!("Standard: nichts geändert.{more}"), vec![])
            }
            Ok((n, errors)) => {
                self.selection.clear();
                self.touch_all();
                let what = if idx.is_some() { "Befund korrigiert" } else { "Standard angewendet" };
                let more = if errors.is_empty() { String::new() } else { format!(" Nicht getauscht: {}", errors.join("; ")) };
                let ch = all_pages(self);
                out(self, true, format!("{what}: {n} Änderungen (ein Rückgängig-Schritt).{more}"), ch)
            }
            Err(e) => {
                self.rollback();
                out(self, false, format!("Korrektur nicht möglich: {e}"), vec![])
            }
        }
    }

    // -------------------------------------------------------------- Regeln bearbeiten

    /// Der gespeicherte Standard (ohne Datei die Vorgabe) mit den Beschriftungen für das Bearbeiten.
    pub fn std_get(&self) -> StdEdit {
        let dir = crate::docs::projdata::company_dir();
        let loaded = Standard::load(&dir);
        StdEdit {
            exists: loaded.is_some(),
            dir: standard::standard_dir(&dir).display().to_string(),
            standard: loaded.unwrap_or_default(),
            text_kinds: TEXT_KINDS.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect(),
            profiles: msformat::session::designation::Profile::ALL.iter().map(|p| (p.id().to_string(), p.name().to_string())).collect(),
        }
    }

    /// Regeln als neue Version mit Notiz speichern. `std.version` ist die Version, die beim Laden gelesen wurde: hat
    /// inzwischen jemand anderes gespeichert, wird abgelehnt.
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
        std.folders = std.folders.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        std.symbol_map.retain(|m| !m.from.trim().is_empty() && !m.to.trim().is_empty());
        for m in std.symbol_map.iter_mut() {
            m.from = m.from.trim().to_uppercase();
            m.to = m.to.trim().to_uppercase();
        }
        // Rollen: nur bekannte, leere Wahl = Vorgabe
        std.symbol_roles = std.symbol_roles.iter().filter(|(k, v)| msproject::roles::def(k).is_some() && !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.trim().to_uppercase())).collect();
        let expected = std.version;
        std.save_new_version(&crate::docs::projdata::company_dir(), expected, note, &msformat::session::today()).map_err(|e| e.to_string())?;
        self.book.set_roles(std.symbol_roles.clone());
        Ok(self.std_get())
    }

    /// Häufigste Textgrössen, Schriften und Strichstärke des geöffneten Schemas in die Regeln übernehmen (nur Vorschlag,
    /// gespeichert wird erst mit `std_save`).
    pub fn std_learn(&mut self, base: Standard) -> Result<Standard, String> {
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).map_err(|e| format!("Blatt {n}: {e}"))?;
        }
        Ok(standard::learn(&base, s))
    }
}

/// `check.standard`: ohne Argument prüfen (Meldung mit der Zahl der Befunde), mit `korrigieren` alle Befunde korrigieren
/// (ohne Kennbuchstaben).
pub fn check_standard_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let fix = arg.map(|a| a.trim().eq_ignore_ascii_case("korrigieren")).unwrap_or(false);
    let run = match w.std_run() {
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
