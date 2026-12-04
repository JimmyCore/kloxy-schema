//! Anlage, Blatt und Ebenen im Kern (Logik aus `msedit`: shell/structui.rs, panels/evalui.rs, sheet/special.rs,
//! shell/pagesui.rs; die Fachlogik liegt in `msformat::session::{structure, tags, pages}` und `msproject::sheetkind`):
//!
//! * `proj.plant.new` (Neue Anlage): Blätter einer Anlage `=H12` (mit Ort `+SGK01`) nach Gewerk anlegen.
//! * `proj.plant.change` (Anlage/Ort ändern): `=Anlage` und `+Ort` für Blätter von bis; die Geräte folgen.
//! * `proj.levels` (Ebenen): `==Funktion` je Anlage und `++Ort` je Ort nach IEC 81346 (nur im Anlagenmodell).
//! * `sheet.props` (Blatt-Eigenschaften): Titel, `=Anlage`, `+Ort`, Index eines Blatts.
//! * `sheet.kind` (Blattart): Automatisch, Elektro, Prinzip; `sheet.template` (Blatt als Vorlage sichern).
//! * Zuletzt geöffnete Projekte (Liste im Nutzerordner).
//!
//! Änderungen am Schema sind ein Rückgängig-Schritt (`checkpoint`, bei Fehler `rollback`). Ebenen, Blattart und
//! Bezeichnungen der Anlagen liegen im Anlagenmodell (`<Name>.schemagpt.json`) und gehören nicht zum Verlauf.
//! Argumente der Befehle sind Text: `schlüssel=wert` getrennt durch `;`, Listen innerhalb eines Werts mit `|`.

use crate::out::{all_pages, current_page, out};
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::plant::pages::FormInfo;
use crate::docs::projdata::{company_dir, ensure_kp, sidecar_save};
use crate::workspace::{Workspace, WorkspaceInfo};
use msformat::session::PageSettings;
use msproject::firma::CompanyProfile;
use msproject::sheetkind::{self, SheetKind};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

// ------------------------------------------------------------------ Gewerke

/// Voreinstellung für eine neue Anlage: Kennbuchstabe, Name, Blätter.
#[derive(Serialize, Clone, Debug)]
pub struct Trade {
    pub letter: &'static str,
    pub name: &'static str,
    pub sheets: Vec<&'static str>,
}

/// Die Gewerke der Gebäudetechnik mit ihren üblichen Blättern (wie im alten Programm).
pub fn trades() -> Vec<Trade> {
    const T: &[(&str, &str, &[&str])] = &[
        ("H", "Heizung", &["Prinzipschema", "Leistungsteil Pumpen", "Steuerung", "DDC Eingänge/Ausgänge"]),
        ("L", "Lüftung / Klima", &["Prinzipschema", "Leistungsteil Ventilatoren", "Klappen und Ventile", "Steuerung / Sicherheitskette", "DDC Eingänge/Ausgänge"]),
        ("K", "Kälte", &["Prinzipschema", "Leistungsteil", "Steuerung", "DDC Eingänge/Ausgänge"]),
        ("S", "Sanitär", &["Prinzipschema", "Leistungsteil Pumpen", "Steuerung"]),
        ("E", "Elektro", &["Einspeisung", "Hauptstromkreis", "Steuerstromkreis"]),
        ("G", "Gebäudeautomation / SGK", &["Einspeisung", "Steuerspannungen", "SPS/DDC-Übersicht", "Bus und Netzwerk"]),
    ];
    T.iter().map(|(l, n, s)| Trade { letter: l, name: n, sheets: s.to_vec() }).collect()
}

// ------------------------------------------------------------------ Übersicht

#[derive(Serialize, Clone, Debug)]
pub struct PageRef {
    pub num: i64,
    pub title: String,
}

/// Blätter einer Anlage an einem Ort.
#[derive(Serialize, Clone, Debug)]
pub struct GroupInfo {
    pub anl: String,
    pub ort: String,
    pub name: String,
    pub pages: Vec<PageRef>,
}

#[derive(Serialize, Clone, Debug, Deserialize, PartialEq)]
pub struct PlantLevel {
    pub anl: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub function: String,
}

#[derive(Serialize, Clone, Debug, Deserialize, PartialEq)]
pub struct PlaceLevel {
    pub ort: String,
    #[serde(default)]
    pub parent: String,
}

/// Was die Fenster „Neue Anlage“, „Anlage/Ort ändern“ und „Ebenen“ brauchen.
#[derive(Serialize, Clone, Debug)]
pub struct StructureInfo {
    pub is_project: bool,
    pub groups: Vec<GroupInfo>,
    pub trades: Vec<Trade>,
    pub forms: Vec<FormInfo>,
    /// Standardformular der Firma, sonst das erste Formular (Pfad); leer, wenn es keines gibt
    pub default_form: String,
    /// freie Anlagenbezeichnung, z. B. „H03“
    pub suggest_anl: String,
    /// erste freie Blattnummer eines neuen Hunderterblocks
    pub suggest_first: i64,
    pub first_page: i64,
    pub last_page: i64,
}

#[derive(Serialize, Clone, Debug)]
pub struct LevelsInfo {
    pub plants: Vec<PlantLevel>,
    pub places: Vec<PlaceLevel>,
    /// Beispiel einer vollständigen Bezeichnung nach IEC 81346
    pub example: String,
}

/// Eigenschaften eines Blatts.
#[derive(Serialize, Clone, Debug)]
pub struct PageProps {
    pub num: i64,
    pub title: String,
    pub anl: String,
    pub ort: String,
    pub idx: String,
    /// Wahl des Nutzers: `auto`, `elektro`, `prinzip`
    pub kind: &'static str,
    /// was daraus folgt: `prinzip`, `elektro` oder `liste`
    pub shown: &'static str,
    pub number: String,
    pub format: String,
    pub is_project: bool,
    /// Bezeichnung der Anlage aus dem Anlagenmodell
    pub plant_name: String,
}

/// Teiländerung eines Blatts: nur gesetzte Felder werden geändert.
#[derive(Deserialize, Default, Clone, Debug)]
pub struct PagePatch {
    pub title: Option<String>,
    pub anl: Option<String>,
    pub ort: Option<String>,
    pub idx: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct PlantNew {
    pub anl: String,
    #[serde(default)]
    pub ort: String,
    #[serde(default)]
    pub name: String,
    pub first: i64,
    pub titles: Vec<String>,
    pub form: String,
}

/// Antwort einer Änderung: Meldung, betroffene Blätter und die neue Blattliste (mit Stand und Flags).
#[derive(Serialize)]
pub struct StructOut {
    pub message: String,
    pub pages: Vec<i64>,
    pub changed: Vec<i64>,
    pub info: WorkspaceInfo,
}

// ------------------------------------------------------------------ Hilfen

/// Kennzeichen ohne führendes `=` oder `+`.
fn code(s: &str, lead: char) -> String {
    s.trim().trim_start_matches(lead).trim().to_string()
}

fn code_ok(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 24 && s.chars().all(|c| !c.is_whitespace() && !c.is_control() && !matches!(c, ';' | '|' | '=' | '+' | '"' | '/' | '\\'))
}

fn one_line(s: &str) -> String {
    s.replace(['\r', '\n', '\t'], " ").trim().to_string()
}

impl Workspace {
    fn guard(&self) -> Result<(), String> {
        if self.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        Ok(())
    }

    fn guard_project(&self) -> Result<(), String> {
        self.guard()?;
        if self.session.as_ref().and_then(|s| s.project()).is_none() {
            return Err("Anlagen und Orte gibt es nur in Projekten (.ewf), nicht im Einzelblatt.".into());
        }
        Ok(())
    }

    fn done_out(&self, message: impl Into<String>, pages: Vec<i64>, changed: Vec<i64>) -> StructOut {
        StructOut { message: message.into(), pages, changed, info: self.info() }
    }

    /// Standardformular: das der Firma, sonst das erste `.ewp` der Formulare.
    fn default_form_path(&self) -> String {
        if let Some(f) = CompanyProfile::load(&company_dir()).and_then(|p| p.form).filter(|f| f.is_file()) {
            return f.display().to_string();
        }
        let forms = self.forms();
        forms.iter().find(|f| f.name.ends_with(".ewp")).or_else(|| forms.first()).map(|f| f.path.clone()).unwrap_or_default()
    }

    // ---------------------------------------------------------------- Übersicht

    pub fn structure_info(&self) -> StructureInfo {
        let Some(s) = self.session.as_ref() else {
            return StructureInfo { is_project: false, groups: vec![], trades: trades(), forms: vec![], default_form: String::new(), suggest_anl: "H01".into(), suggest_first: 100, first_page: 0, last_page: 0 };
        };
        let names = self.kp.as_ref().map(|k| k.anlagen.clone()).unwrap_or_default();
        let groups: Vec<GroupInfo> = s
            .page_groups()
            .into_iter()
            .map(|g| GroupInfo { name: names.get(&g.anl).cloned().unwrap_or_default(), anl: g.anl, ort: g.ort, pages: g.pages.into_iter().map(|(num, title)| PageRef { num, title }).collect() })
            .collect();
        let nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
        let max = nums.iter().copied().max().unwrap_or(0);
        let mut k = 1;
        while groups.iter().any(|g| g.anl == format!("H{k:02}")) {
            k += 1;
        }
        StructureInfo {
            is_project: s.project().is_some(),
            groups,
            trades: trades(),
            forms: self.forms(),
            default_form: self.default_form_path(),
            suggest_anl: format!("H{k:02}"),
            // Blockweise je Anlage (100–199 …), wie in der Praxis üblich
            suggest_first: ((max / 100) + 1) * 100,
            first_page: nums.iter().copied().min().unwrap_or(0),
            last_page: max,
        }
    }

    // ---------------------------------------------------------------- Neue Anlage

    /// Legt die Blätter einer neuen Anlage an (ein Rückgängig-Schritt). Die Bezeichnung kommt ins Anlagenmodell.
    pub fn plant_new(&mut self, p: PlantNew) -> Result<StructOut, String> {
        self.guard_project()?;
        let anl = code(&p.anl, '=');
        let ort = code(&p.ort, '+');
        if !code_ok(&anl) {
            return Err("Anlage: ein kurzes Kennzeichen ohne Leerzeichen, z. B. H12.".into());
        }
        if !ort.is_empty() && !code_ok(&ort) {
            return Err("Ort: ein kurzes Kennzeichen ohne Leerzeichen, z. B. SGK01.".into());
        }
        let titles: Vec<String> = p.titles.iter().map(|t| one_line(t)).filter(|t| !t.is_empty()).collect();
        if titles.is_empty() {
            return Err("Mindestens ein Blatt mit Titel angeben.".into());
        }
        if titles.len() > 60 {
            return Err("Höchstens 60 Blätter auf einmal.".into());
        }
        if p.first < 1 || p.first > 99_999 {
            return Err("Erstes Blatt: eine Nummer von 1 bis 99999.".into());
        }
        let form = PathBuf::from(p.form.trim());
        if !form.is_file() {
            return Err("Das Formular gibt es nicht. Ein Formular (.ewp) wählen.".into());
        }
        self.checkpoint();
        match self.session.as_mut().expect("Projekt offen: guard_project weiter oben").create_plant(&anl, &ort, p.first, &titles, &form) {
            Err(e) => {
                self.rollback();
                Err(format!("Anlage konnte nicht angelegt werden: {e}"))
            }
            Ok(nums) => {
                let mut note = String::new();
                let name = one_line(&p.name);
                if !name.is_empty() {
                    self.mark_side();
                    if let Some(kp) = ensure_kp(self) {
                        kp.anlagen.insert(anl.clone(), name);
                    }
                    if let Err(e) = sidecar_save(self) {
                        note = format!(" ({e})");
                    }
                }
                self.selection.clear();
                self.touch_all();
                let list = nums.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
                let place = if ort.is_empty() { String::new() } else { format!(" +{ort}") };
                let ch = all_pages(self);
                Ok(self.done_out(format!("Anlage ={anl}{place} angelegt: Blätter {list}.{note}"), nums, ch))
            }
        }
    }

    // ---------------------------------------------------------------- Anlage/Ort ändern

    /// `=Anlage` und/oder `+Ort` für die Blätter `from..=to` ändern; die Kennzeichen der Geräte darauf folgen.
    pub fn plant_change(&mut self, from: i64, to: i64, anl: Option<String>, ort: Option<String>) -> Result<StructOut, String> {
        self.guard_project()?;
        let anl = anl.map(|a| code(&a, '='));
        let ort = ort.map(|o| code(&o, '+'));
        if anl.is_none() && ort.is_none() {
            return Err("Nichts zu ändern: =Anlage oder +Ort angeben.".into());
        }
        if anl.as_deref().map(|a| !a.is_empty() && !code_ok(a)).unwrap_or(false) {
            return Err("Anlage: ein kurzes Kennzeichen ohne Leerzeichen, z. B. H12.".into());
        }
        if ort.as_deref().map(|o| !o.is_empty() && !code_ok(o)).unwrap_or(false) {
            return Err("Ort: ein kurzes Kennzeichen ohne Leerzeichen, z. B. SGK01.".into());
        }
        if from > to {
            return Err("„Von Blatt“ darf nicht grösser sein als „Bis Blatt“.".into());
        }
        let targets: Vec<i64> = self.session.as_ref().expect("Projekt offen: guard_project weiter oben").page_list().iter().map(|p| p.0).filter(|n| *n >= from && *n <= to).collect();
        if targets.is_empty() {
            return Err(format!("Zwischen Blatt {from} und {to} gibt es kein Blatt."));
        }
        let before: Vec<Option<PageSettings>> = targets.iter().map(|n| self.session.as_ref().expect("Projekt offen: guard_project weiter oben").page_settings(*n)).collect();
        self.checkpoint();
        let r = self.session.as_mut().expect("Projekt offen: guard_project weiter oben").change_anl_ort(from, to, anl.as_deref(), ort.as_deref());
        match r {
            Err(e) => {
                self.rollback();
                Err(format!("Anlage/Ort konnten nicht geändert werden: {e}"))
            }
            Ok(tags) => {
                let after: Vec<Option<PageSettings>> = targets.iter().map(|n| self.session.as_ref().expect("Projekt offen: guard_project weiter oben").page_settings(*n)).collect();
                if before == after && tags == 0 {
                    self.drop_checkpoint();
                    return Ok(self.done_out("Anlage/Ort: alles stand schon so.", vec![], vec![]));
                }
                self.selection.clear();
                self.touch_all();
                let n = before.iter().zip(&after).filter(|(a, b)| a != b).count();
                let ch = all_pages(self);
                Ok(self.done_out(format!("Anlage/Ort geändert: {n} Blätter, {tags} Kennzeichen."), targets, ch))
            }
        }
    }

    // ---------------------------------------------------------------- Ebenen == ++

    /// Anlagen und Orte des Schemas mit ihren Ebenen aus dem Anlagenmodell.
    pub fn levels(&self) -> LevelsInfo {
        let kp = self.kp.clone().unwrap_or_default();
        let mut plants: Vec<PlantLevel> = Vec::new();
        let mut places: Vec<PlaceLevel> = Vec::new();
        if let Some(s) = self.session.as_ref() {
            for g in s.page_groups() {
                if !g.anl.is_empty() && !plants.iter().any(|p| p.anl == g.anl) {
                    plants.push(PlantLevel { name: kp.anlagen.get(&g.anl).cloned().unwrap_or_default(), function: kp.functions.get(&g.anl).cloned().unwrap_or_default(), anl: g.anl.clone() });
                }
                if !g.ort.is_empty() && !places.iter().any(|p| p.ort == g.ort) {
                    places.push(PlaceLevel { parent: kp.locations.get(&g.ort).cloned().unwrap_or_default(), ort: g.ort.clone() });
                }
            }
        }
        let example = match (plants.first(), places.first()) {
            (Some(p), Some(o)) => kp.full_designation(&p.anl, &o.ort, "-K1"),
            (Some(p), None) => kp.full_designation(&p.anl, "", "-K1"),
            _ => String::new(),
        };
        LevelsInfo { plants, places, example }
    }

    /// Ebenen setzen: leere Werte entfernen den Eintrag. Anlagenmodell, kein Rückgängig-Schritt.
    pub fn levels_set(&mut self, plants: &[PlantLevel], places: &[PlaceLevel]) -> Result<String, String> {
        self.guard()?;
        let bad = |s: &str| s.chars().count() > 60 || s.contains([';', '\n', '\r', '|']);
        for p in plants {
            if !code_ok(&p.anl) {
                return Err(format!("Anlage „{}“ ist kein gültiges Kennzeichen.", p.anl));
            }
            if bad(&p.name) || bad(&p.function) {
                return Err(format!("Anlage ={}: Bezeichnung oder Funktion zu lang oder mit Sonderzeichen (; | Zeilenumbruch).", p.anl));
            }
        }
        for o in places {
            if !code_ok(&o.ort) {
                return Err(format!("Ort „{}“ ist kein gültiges Kennzeichen.", o.ort));
            }
            if bad(&o.parent) {
                return Err(format!("Ort +{}: übergeordneter Ort zu lang oder mit Sonderzeichen.", o.ort));
            }
        }
        let Some(kp) = ensure_kp(self) else { return Err("Kein Schema geöffnet.".into()) };
        let before = (kp.anlagen.clone(), kp.functions.clone(), kp.locations.clone());
        let put = |m: &mut std::collections::BTreeMap<String, String>, k: &str, v: &str| {
            let v = v.trim();
            if v.is_empty() {
                m.remove(k);
            } else {
                m.insert(k.to_string(), v.to_string());
            }
        };
        for p in plants {
            put(&mut kp.anlagen, &p.anl, &p.name);
            put(&mut kp.functions, &p.anl, &p.function);
        }
        for o in places {
            put(&mut kp.locations, &o.ort, &o.parent);
        }
        if before == (kp.anlagen.clone(), kp.functions.clone(), kp.locations.clone()) {
            return Ok("Ebenen unverändert.".into());
        }
        sidecar_save(self)?;
        self.gen += 1;
        Ok("Ebenen gespeichert: erscheinen in Geräteliste, Bauteilliste und Datenpunktliste.".into())
    }

    // ---------------------------------------------------------------- Blatt-Eigenschaften

    pub fn page_props(&self, num: i64) -> Option<PageProps> {
        let s = self.session.as_ref()?;
        let doc = s.doc(num)?;
        let h = doc.header();
        let st = s.page_settings(num).unwrap_or_default();
        let title = s.page_list().into_iter().find(|p| p.0 == num).map(|p| p.1).unwrap_or_default();
        let choice = self.kp.as_ref().map(|k| sheetkind::choice(k, num)).unwrap_or_default();
        let list = doc.objects.iter().any(|o| matches!(o.kind().as_str(), "List" | "Work"));
        let shown = if s.is_principle_sheet(num) {
            "prinzip"
        } else if list {
            "liste"
        } else {
            "elektro"
        };
        let clean = |t: &str| if t.trim() == "-" { String::new() } else { t.trim().to_string() };
        let anl = clean(&st.anl);
        Some(PageProps {
            num,
            title: if st.title.trim().is_empty() { title } else { st.title.clone() },
            plant_name: self.kp.as_ref().and_then(|k| k.anlagen.get(&anl).cloned()).unwrap_or_default(),
            anl,
            ort: clean(&st.ort),
            idx: st.idx.trim().to_string(),
            kind: match choice {
                SheetKind::Auto => "auto",
                SheetKind::Electrical => "elektro",
                SheetKind::Principle => "prinzip",
            },
            shown,
            number: h.number.to_string(),
            format: h.format.to_string(),
            is_project: s.project().is_some(),
        })
    }

    /// Titel, `=Anlage`, `+Ort` und Index eines Blatts ändern (ein Rückgängig-Schritt). Ändert sich Anlage oder Ort,
    /// folgen die Kennzeichen der Geräte auf dem Blatt.
    pub fn page_props_set(&mut self, num: i64, patch: &PagePatch) -> Result<StructOut, String> {
        self.guard_project()?;
        let cur = self.page_props(num).ok_or_else(|| format!("Blatt {num} gibt es nicht."))?;
        let title = patch.title.as_ref().map(|t| one_line(t));
        if title.as_deref() == Some("") {
            return Err("Der Titel darf nicht leer sein.".into());
        }
        let anl = patch.anl.as_ref().map(|a| code(a, '='));
        let ort = patch.ort.as_ref().map(|o| code(o, '+'));
        let idx = patch.idx.as_ref().map(|i| one_line(i));
        if anl.as_deref().map(|a| !a.is_empty() && !code_ok(a)).unwrap_or(false) {
            return Err("Anlage: ein kurzes Kennzeichen ohne Leerzeichen, z. B. H12.".into());
        }
        if ort.as_deref().map(|o| !o.is_empty() && !code_ok(o)).unwrap_or(false) {
            return Err("Ort: ein kurzes Kennzeichen ohne Leerzeichen, z. B. SGK01.".into());
        }
        if idx.as_deref().map(|i| i.chars().count() > 12).unwrap_or(false) {
            return Err("Index: höchstens 12 Zeichen.".into());
        }
        let new_title = title.filter(|t| *t != cur.title);
        let new_anl = anl.filter(|a| *a != cur.anl);
        let new_ort = ort.filter(|o| *o != cur.ort);
        let new_idx = idx.filter(|i| *i != cur.idx);
        if new_title.is_none() && new_anl.is_none() && new_ort.is_none() && new_idx.is_none() {
            return Ok(self.done_out("Blatt unverändert.", vec![num], vec![]));
        }
        self.checkpoint();
        let r: std::io::Result<()> = (|| {
            let s = self.session.as_mut().expect("Projekt offen: guard_project weiter oben");
            if new_title.is_some() || new_idx.is_some() {
                let mut st = s.page_settings(num).unwrap_or_default();
                if let Some(t) = &new_title {
                    st.title = t.clone();
                }
                if let Some(i) = &new_idx {
                    st.idx = i.clone();
                }
                s.set_page_settings(num, &st);
            }
            if new_anl.is_some() || new_ort.is_some() {
                s.change_anl_ort(num, num, new_anl.as_deref(), new_ort.as_deref())?;
            }
            Ok(())
        })();
        match r {
            Err(e) => {
                self.rollback();
                Err(format!("Blatt konnte nicht geändert werden: {e}"))
            }
            Ok(()) => {
                self.touch_all();
                let ch = all_pages(self);
                Ok(self.done_out(format!("Blatt {num} geändert."), vec![num], ch))
            }
        }
    }

    // ---------------------------------------------------------------- Blattart

    /// Blattart wählen: `auto`, `elektro` oder `prinzip`. Steht im Anlagenmodell, kein Rückgängig-Schritt.
    pub fn sheet_kind_set(&mut self, num: i64, kind: &str) -> Result<StructOut, String> {
        self.guard()?;
        let k = match kind.trim().to_lowercase().as_str() {
            "auto" | "automatisch" => SheetKind::Auto,
            "elektro" | "stromlauf" | "stromlaufplan" => SheetKind::Electrical,
            "prinzip" | "prinzipschema" => SheetKind::Principle,
            other => return Err(format!("Blattart „{other}“ gibt es nicht (auto, elektro, prinzip).")),
        };
        if self.session.as_ref().and_then(|s| s.doc(num)).is_none() {
            return Err(format!("Blatt {num} gibt es nicht."));
        }
        let _ = ensure_kp(self);
        let (Some(kp), Some(s)) = (self.kp.as_mut(), self.session.as_mut()) else { return Err("Kein Schema geöffnet.".into()) };
        if sheetkind::choice(kp, num) == k {
            return Ok(self.done_out(format!("Blatt {num}: Blattart war schon {}.", k.label()), vec![num], vec![]));
        }
        sheetkind::set_kind(kp, s, num, k);
        sidecar_save(self)?;
        self.touch(num);
        Ok(self.done_out(format!("Blatt {num}: Blattart {}.", k.label()), vec![num], vec![num]))
    }

    /// Die gewählte Blattart wandert mit dem Blatt (`to`) oder fällt weg (`None`, Blatt entfernt).
    pub(crate) fn sheet_kind_follow(&mut self, from: i64, to: Option<i64>) {
        let Some(kp) = self.kp.as_mut() else { return };
        let Some(k) = kp.sheet_kinds.remove(&from) else { return };
        if let Some(t) = to {
            kp.sheet_kinds.insert(t, k);
        }
        if let Some(s) = self.session.as_mut() {
            sheetkind::apply(kp, s);
        }
        let _ = sidecar_save(self);
    }

    /// Die Kopie eines Blatts bekommt dieselbe Blattart wie das Original (falls dort von Hand gesetzt).
    pub(crate) fn sheet_kind_copy(&mut self, from: i64, to: i64) {
        let Some(kp) = self.kp.as_mut() else { return };
        let Some(k) = kp.sheet_kinds.get(&from).cloned() else { return };
        kp.sheet_kinds.insert(to, k);
        if let Some(s) = self.session.as_mut() {
            sheetkind::apply(kp, s);
        }
        let _ = sidecar_save(self);
    }

    /// Blattnummern des Anlagenmodells folgen einem verschobenen (`to`) oder entfernten (`None`) Blatt: Listenblätter
    /// (`table_pages`), Beschriftungen und Datenpunkt-Marken am Prinzip. Gehört in denselben Rückgängig-Schritt (`mark_side`).
    pub(crate) fn plant_pages_follow(&mut self, from: i64, to: Option<i64>) {
        let Some(kp) = self.kp.as_mut() else { return };
        let mut changed = false;
        for list in kp.table_pages.values_mut() {
            if list.contains(&from) {
                changed = true;
                match to {
                    Some(t) => {
                        for p in list.iter_mut().filter(|p| **p == from) {
                            *p = t;
                        }
                        list.dedup();
                    }
                    None => list.retain(|p| *p != from),
                }
            }
        }
        kp.table_pages.retain(|_, v| !v.is_empty());
        let plant = &mut kp.plant;
        if plant.princ_labels.iter().any(|l| l.page == from) {
            changed = true;
            match to {
                Some(t) => plant.princ_labels.iter_mut().filter(|l| l.page == from).for_each(|l| l.page = t),
                None => plant.princ_labels.retain(|l| l.page != from),
            }
        }
        if plant.dp_marks.iter().any(|m| m.page == from) {
            changed = true;
            match to {
                Some(t) => plant.dp_marks.iter_mut().filter(|m| m.page == from).for_each(|m| m.page = t),
                None => plant.dp_marks.retain(|m| m.page != from),
            }
        }
        if changed {
            let _ = sidecar_save(self);
        }
    }

    /// Das Blatt als eigenständiges Dokument (`.ewd`) sichern. Kein Rückgängig-Schritt, das Schema bleibt.
    pub fn save_template(&self, num: i64, path: &Path) -> Result<PathBuf, String> {
        let Some(s) = self.session.as_ref() else { return Err("Kein Schema geöffnet.".into()) };
        let target = template_target(path);
        if let Some(dir) = target.parent().filter(|p| !p.as_os_str().is_empty() && !p.is_dir()) {
            return Err(format!("Der Ordner {} gibt es nicht.", dir.display()));
        }
        s.save_page_as_template(num, &target).map_err(|e| format!("Vorlage konnte nicht gesichert werden: {e}"))?;
        Ok(target)
    }
}

/// Der Zielpfad einer Blattvorlage: immer mit der Endung `.ewd`.
fn template_target(path: &Path) -> PathBuf {
    let mut target = path.to_path_buf();
    if target.extension().map(|e| !e.eq_ignore_ascii_case("ewd")).unwrap_or(true) {
        let mut n = target.as_os_str().to_owned();
        n.push(".ewd");
        target = PathBuf::from(n);
    }
    target
}

// ------------------------------------------------------------------ Befehle

/// `proj.plant.new`: `anl=H12;ort=SGK01;name=Heizgruppe Nord;erstes=100;blaetter=Titel1|Titel2;formular=<Pfad>`.
/// Ohne `blaetter` gelten die des Gewerks (`gewerk=H`), ohne `formular` das Standardformular.
pub fn plant_new_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let info = w.structure_info();
    let anl = get(&a, &["anl", "anlage", ""]).map(str::to_string).unwrap_or_else(|| info.suggest_anl.clone());
    let trade = get(&a, &["gewerk"]).map(|g| g.trim().to_uppercase());
    let titles: Vec<String> = match get(&a, &["blaetter", "blätter", "titel"]) {
        Some(t) => t.split('|').map(|s| s.to_string()).collect(),
        None => {
            let letter = trade.unwrap_or_else(|| code(&anl, '=').chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_default());
            match info.trades.iter().find(|t| t.letter == letter) {
                Some(t) => t.sheets.iter().map(|s| s.to_string()).collect(),
                None => return out(w, false, "Blätter fehlen: „blaetter=Titel1|Titel2“ angeben oder ein Gewerk (H, L, K, S, E, G).", vec![]),
            }
        }
    };
    let first = match get(&a, &["erstes", "first", "von"]) {
        Some(v) => match v.trim().parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("Erstes Blatt „{v}“ ist keine Zahl."), vec![]),
        },
        None => info.suggest_first,
    };
    let form = get(&a, &["formular", "form"]).map(str::to_string).unwrap_or(info.default_form);
    let p = PlantNew { anl, ort: get(&a, &["ort"]).unwrap_or("").to_string(), name: get(&a, &["name", "bezeichnung"]).unwrap_or("").to_string(), first, titles, form };
    match w.plant_new(p) {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `proj.plant.change`: `von=100;bis=199;anl=H13;ort=SGK02` (nur die genannten Teile ändern sich).
pub fn plant_change_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let num = |keys: &[&str]| -> Result<Option<i64>, String> {
        match get(&a, keys) {
            None => Ok(None),
            Some(v) => v.trim().parse::<i64>().map(Some).map_err(|_| format!("„{v}“ ist keine Blattnummer.")),
        }
    };
    let (from, to) = match (num(&["von", "from"]), num(&["bis", "to"]), num(&["blatt", "page"])) {
        (Ok(f), Ok(t), Ok(b)) => match (f.or(b), t.or(b)) {
            (Some(f), Some(t)) => (f, t),
            _ => return out(w, false, "Blätter fehlen: „von=100;bis=199“ oder „blatt=12“.", vec![]),
        },
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return out(w, false, e, vec![]),
    };
    match w.plant_change(from, to, get(&a, &["anl", "anlage"]).map(str::to_string), get(&a, &["ort"]).map(str::to_string)) {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `proj.levels`: ohne Argument die Ebenen als Meldung; sonst `name:H12=Heizgruppe;fn:H12=0100;ort:SGK01=B1.E2`.
pub fn levels_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let info = w.levels();
    let a = parse_args(arg);
    if a.is_empty() {
        let p: Vec<String> = info.plants.iter().map(|p| format!("={} {}{}", p.anl, if p.name.is_empty() { "–" } else { &p.name }, if p.function.is_empty() { String::new() } else { format!(" (=={})", p.function) })).collect();
        let o: Vec<String> = info.places.iter().map(|o| format!("+{}{}", o.ort, if o.parent.is_empty() { String::new() } else { format!(" (++{})", o.parent) })).collect();
        return out(w, true, format!("Ebenen: Anlagen {}, Orte {}. Beispiel: {}", if p.is_empty() { "–".into() } else { p.join(", ") }, if o.is_empty() { "–".into() } else { o.join(", ") }, info.example), vec![]);
    }
    let (mut plants, mut places) = (info.plants, info.places);
    for (k, v) in &a {
        // „name:H12“ → Schlüssel und Ziel (parse_args hat klein geschrieben, die Kennzeichen vergleichen ohne Gross/Klein)
        let Some((what, key)) = k.split_once(':') else { return out(w, false, format!("„{k}“: erwartet name:Anlage, fn:Anlage oder ort:Ort."), vec![]) };
        let key = key.trim().trim_start_matches(['=', '+']);
        match what {
            "name" | "fn" | "funktion" => match plants.iter_mut().find(|p| p.anl.eq_ignore_ascii_case(key)) {
                Some(p) => {
                    if what == "name" {
                        p.name = v.clone();
                    } else {
                        p.function = v.clone();
                    }
                }
                None => return out(w, false, format!("Anlage ={key} gibt es in diesem Schema nicht."), vec![]),
            },
            "ort" | "parent" => match places.iter_mut().find(|o| o.ort.eq_ignore_ascii_case(key)) {
                Some(o) => o.parent = v.clone(),
                None => return out(w, false, format!("Ort +{key} gibt es in diesem Schema nicht."), vec![]),
            },
            other => return out(w, false, format!("„{other}“ kennt der Befehl nicht (name, fn, ort)."), vec![]),
        }
    }
    match w.levels_set(&plants, &places) {
        Ok(m) => out(w, true, m, vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `sheet.props`: `blatt=12;titel=…;anl=…;ort=…;index=…`; ohne Blatt das gezeigte.
pub fn sheet_props_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let num = match get(&a, &["blatt", "page"]) {
        Some(v) => match v.trim().parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("„{v}“ ist keine Blattnummer."), vec![]),
        },
        None => current_page(w),
    };
    let patch = PagePatch { title: get(&a, &["titel", "title"]).map(str::to_string), anl: get(&a, &["anl", "anlage"]).map(str::to_string), ort: get(&a, &["ort"]).map(str::to_string), idx: get(&a, &["index", "idx"]).map(str::to_string) };
    if patch.title.is_none() && patch.anl.is_none() && patch.ort.is_none() && patch.idx.is_none() {
        return match w.page_props(num) {
            Some(p) => out(w, true, format!("Blatt {}: „{}“, ={}, +{}, Index {}, {}", p.num, p.title, p.anl, p.ort, if p.idx.is_empty() { "–" } else { &p.idx }, p.shown), vec![]),
            None => out(w, false, format!("Blatt {num} gibt es nicht."), vec![]),
        };
    }
    match w.page_props_set(num, &patch) {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `sheet.kind`: `blatt=12;art=auto|elektro|prinzip`.
pub fn sheet_kind_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let num = match get(&a, &["blatt", "page"]).map(|v| v.trim().parse::<i64>()) {
        Some(Ok(n)) => n,
        Some(Err(_)) => return out(w, false, "Blattnummer ist keine Zahl.", vec![]),
        None => current_page(w),
    };
    let Some(kind) = get(&a, &["art", "kind", ""]) else { return out(w, false, "Blattart fehlt: art=auto, elektro oder prinzip.", vec![]) };
    match w.sheet_kind_set(num, kind) {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `sheet.template`: Argument ist der Zielpfad (`.ewd`); gesichert wird das gezeigte Blatt (`blatt=N;datei=…` auch möglich).
pub fn sheet_template_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let raw = arg.unwrap_or("").trim();
    let (num, path) = if raw.contains("datei=") {
        let a = parse_args(arg);
        (get(&a, &["blatt", "page"]).and_then(|v| v.trim().parse::<i64>().ok()), get(&a, &["datei", "pfad"]).unwrap_or("").to_string())
    } else {
        (None, raw.to_string())
    };
    if path.is_empty() {
        return out(w, false, "Kein Ziel angegeben.", vec![]);
    }
    let num = num.unwrap_or_else(|| current_page(w));
    // geprüft wird der Pfad mit der Endung `.ewd`, in den wirklich geschrieben wird
    if template_target(Path::new(&path)).exists() {
        return out(w, false, "Die Datei gibt es schon; sie wird nicht überschrieben.", vec![]);
    }
    match w.save_template(num, Path::new(&path)) {
        Ok(p) => out(w, true, format!("Blatt {num} als Vorlage gesichert: {}", p.display()), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

// ------------------------------------------------------------------ Zuletzt geöffnet

/// Ein zuletzt geöffnetes Projekt.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Recent {
    pub path: String,
    pub name: String,
    /// Zeitpunkt des Öffnens (Unix-Sekunden)
    pub when: u64,
    /// den Ordner oder die Datei gibt es noch
    #[serde(default, skip_deserializing)]
    pub exists: bool,
}

const RECENT_MAX: usize = 12;
static RECENT_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Ablageort der Liste für Tests und Sonderfälle ändern (`None`: `%APPDATA%\SchemaGPT\zuletzt.json`).
pub fn set_recent_file(file: Option<PathBuf>) {
    *RECENT_FILE.lock().unwrap_or_else(|e| e.into_inner()) = file;
}

fn recent_file() -> Option<PathBuf> {
    if let Some(f) = RECENT_FILE.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(f);
    }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SchemaGPT").join("zuletzt.json"))
}

fn same_path(a: &str, b: &str) -> bool {
    let n = |s: &str| s.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    n(a) == n(b)
}

/// Die Liste aus `file` lesen (neueste zuerst); eine fehlende oder kaputte Datei gibt eine leere Liste.
pub fn recent_read(file: &Path) -> Vec<Recent> {
    let mut v: Vec<Recent> = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    v.truncate(RECENT_MAX);
    for r in &mut v {
        r.exists = Path::new(&r.path).exists();
    }
    v
}

fn recent_write(file: &Path, list: &[Recent]) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tmp = file.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, data).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("{}: {e}", file.display()))
}

/// `path` an den Anfang der Liste in `file` setzen (doppelte Einträge verschwinden, höchstens zwölf bleiben).
pub fn recent_add_to(file: &Path, path: &Path, now: u64) -> Result<(), String> {
    let p = path.display().to_string();
    let mut list: Vec<Recent> = recent_read(file);
    list.retain(|r| !same_path(&r.path, &p));
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.clone());
    list.insert(0, Recent { path: p, name, when: now, exists: true });
    list.truncate(RECENT_MAX);
    recent_write(file, &list)
}

/// Eintrag aus der Liste in `file` nehmen (`None`: die ganze Liste leeren).
pub fn recent_remove_from(file: &Path, path: Option<&str>) -> Result<(), String> {
    let mut list = recent_read(file);
    match path {
        Some(p) => list.retain(|r| !same_path(&r.path, p)),
        None => list.clear(),
    }
    recent_write(file, &list)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn recent_list() -> Vec<Recent> {
    recent_file().map(|f| recent_read(&f)).unwrap_or_default()
}

/// Ein geöffnetes Projekt merken. Pfade im Temp-Ordner (Tests, Entwürfe) bleiben ausser Betracht, ausser
/// der Ablageort ist ausdrücklich gesetzt. Fehler sind unwichtig und bleiben still.
pub fn recent_add(path: &Path) {
    let explicit = RECENT_FILE.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    if !explicit && (path.starts_with(std::env::temp_dir()) || in_dev_tree(path)) {
        return;
    }
    if let Some(f) = recent_file() {
        let _ = recent_add_to(&f, path, unix_now());
    }
}

/// Liegt `path` in den Testdaten oder im Build-Ordner des Quellbaums (Tests, Arbeitskopien beim Entwickeln)? Die
/// gehören nicht in die Liste des Nutzers.
fn in_dev_tree(path: &Path) -> bool {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let Ok(p) = path.canonicalize() else { return false };
    ["testdata", "target"].iter().any(|d| root.join(d).canonicalize().is_ok_and(|b| p.starts_with(b)))
}

pub fn recent_remove(path: Option<&str>) -> Result<(), String> {
    match recent_file() {
        Some(f) => recent_remove_from(&f, path),
        None => Ok(()),
    }
}
