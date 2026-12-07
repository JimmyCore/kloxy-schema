//! Revisionen als Kernfunktionen (Logik aus `msedit`: panels/revisionui.rs; die Fachlogik liegt in
//! `msformat::revision` und `msformat::session::titleblock`). Die Listenblätter stehen in `lists.rs`.
//!
//! Revisionen sind der Änderungsstand des Schemas. Die Daten liegen neben dem Schema in `<Name>.schemagpt/`
//! (`revisions.json` + `.bak`, `snapshots/<id>/` mit gepackten Kopien der freigegebenen Stände), dasselbe Format wie
//! das alte Programm. Ins Schema kommen nur: der Index der Blätter (`PAGES idx`), das Änderungsblatt, die Zeilen
//! „Änderung / Datum / Visum“ im Schriftfeld und auf Wunsch Revisionswolken. Der Revisionsspeicher wird sofort
//! gespeichert (kein Schnappschuss); alles im Schema ist ein Rückgängig-Schritt.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::{all_pages, out};
use crate::workspace::Workspace;
use msformat::project::Project;
use msformat::revision::{extract_snapshot, write_snapshot, ChangeKind, IndexScheme, SheetRevision};
use msformat::session::titleblock::ChangeRow;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

// ================================================================== Revisionen

/// Einstellungen der Revisionsverwaltung (im Speicher `settings`).
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct RevSettings {
    /// "letters" | "numbers" | "list"
    pub scheme: String,
    pub width: usize,
    /// durch Komma getrennt, für "list"
    pub list: String,
    /// Stufen einer Revision; die letzte gibt frei (friert ein)
    pub statuses: Vec<String>,
    /// Index des ersten Stands ("-" = noch nichts freigegeben)
    pub base_index: String,
    /// nur Blätter mit Änderungen bekommen den neuen Index (sonst alle)
    pub index_changed_only: bool,
    pub sheet_enabled: bool,
    /// Änderungen in die Zeilen „Änderung / Datum / Visum“ des Schriftfelds eintragen
    pub title_block: bool,
    /// beim Freigeben Revisionswolken um die Änderungen zeichnen
    pub clouds: bool,
    pub sheet_page: Option<i64>,
    pub sheet_title: String,
    pub author: String,
}

impl Default for RevSettings {
    fn default() -> Self {
        RevSettings {
            scheme: "letters".into(),
            width: 2,
            list: "A, B, C, D, E, F, G, H".into(),
            statuses: vec!["In Arbeit".into(), "Zur Prüfung".into(), "Freigegeben".into()],
            base_index: "-".into(),
            index_changed_only: true,
            sheet_enabled: true,
            title_block: true,
            clouds: false,
            sheet_page: None,
            sheet_title: "Änderungen".into(),
            author: std::env::var("USERNAME").unwrap_or_default(),
        }
    }
}

impl RevSettings {
    pub fn scheme(&self) -> IndexScheme {
        match self.scheme.as_str() {
            "numbers" => IndexScheme::Numbers(self.width.max(1)),
            "list" => IndexScheme::List(self.list.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()),
            _ => IndexScheme::Letters,
        }
    }
}

/// Ein Eintrag der Änderungsliste einer Revision.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct ChangeRec {
    pub page: i64,
    pub kind: String,
    pub what: String,
    pub key: String,
    pub new_box: Option<[f64; 4]>,
    pub old_box: Option<[f64; 4]>,
    #[serde(default)]
    pub manual: bool,
    /// aus der Tabelle genommen (bleibt in der Liste, grau)
    #[serde(default)]
    pub excluded: bool,
    /// von Hand umformuliert: wird beim Aktualisieren nicht überschrieben
    #[serde(default)]
    pub edited: bool,
    /// Objekte der Änderung im aktuellen / alten Blatt (zum Einfärben), nur für die offene Revision gültig
    #[serde(default)]
    pub new_objs: Vec<kxmodel::ElementId>,
    #[serde(default)]
    pub old_objs: Vec<kxmodel::ElementId>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Revision {
    pub id: String,
    pub index: String,
    pub date: String,
    pub author: String,
    pub title: String,
    pub status: String,
    pub frozen: bool,
    pub changes: Vec<ChangeRec>,
}

/// Inhalt von `revisions.json`.
#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Store {
    pub version: u32,
    pub settings: RevSettings,
    pub revisions: Vec<Revision>,
}

/// Eine Zeile der Revisionsliste.
#[derive(Serialize, Clone, Debug)]
pub struct RevRow {
    pub id: String,
    pub index: String,
    pub date: String,
    pub author: String,
    pub title: String,
    pub status: String,
    pub frozen: bool,
    /// Zahl der Einträge ohne die ausgenommenen
    pub changes: usize,
    pub pages: Vec<i64>,
}

/// Stand der Revisionen für die Oberfläche.
#[derive(Serialize, Clone, Debug)]
pub struct RevInfo {
    /// die Revisionsverwaltung läuft (es gibt `revisions.json`)
    pub tracking: bool,
    /// Revisionen gibt es nur in Projekten (.ewf)
    pub available: bool,
    pub dir: Option<String>,
    pub settings: RevSettings,
    /// älteste zuerst
    pub revisions: Vec<RevRow>,
    /// Id der offenen (noch nicht freigegebenen) Revision
    pub open: Option<String>,
    /// Index der nächsten Revision (oder der offenen)
    pub next_index: String,
    /// Index des letzten freigegebenen Stands
    pub current_index: String,
    /// Änderungsblatt des Projekts
    pub sheet_page: Option<i64>,
    /// Eine Freigabe wurde unterbrochen (Absturz): Reste in `snapshots/`, neue Freigabe gesperrt, bis `rev_recover` lief
    pub interrupted: bool,
}

/// Ergebnis einer Änderung an den Revisionen.
#[derive(Serialize, Clone, Debug)]
pub struct RevOut {
    pub message: String,
    pub changed: Vec<i64>,
    pub info: RevInfo,
}

/// Bearbeiten einer Revision (der Dialog „Revision ändern“).
#[derive(Clone, Deserialize, Debug, Default)]
pub struct RevEdit {
    pub title: Option<String>,
    pub date: Option<String>,
    pub author: Option<String>,
    /// ersetzt die Einträge (auch die einer freigegebenen Revision)
    pub entries: Option<Vec<ChangeRec>>,
}

/// "2026-11-17" → "17.11.26"
fn short_date(d: &str) -> String {
    let p: Vec<&str> = d.trim().split('-').collect();
    if p.len() == 3 && p[0].len() == 4 && p[0].chars().all(|c| c.is_ascii_digit()) {
        format!("{}.{}.{}", p[2], p[1], &p[0][2..])
    } else {
        d.trim().to_string()
    }
}

/// "andrin.witschi" → "AW", "AW" → "AW"
fn initials(author: &str) -> String {
    let a = author.trim();
    if a.chars().count() <= 3 {
        return a.to_uppercase();
    }
    a.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).flat_map(|c| c.to_uppercase()).take(3).collect()
}

fn kind_of(label: &str) -> ChangeKind {
    [ChangeKind::New, ChangeKind::Changed, ChangeKind::Moved, ChangeKind::Removed, ChangeKind::PageNew, ChangeKind::PageRemoved].into_iter().find(|k| k.label() == label).unwrap_or(ChangeKind::Changed)
}

/// Zeilen der Änderungstabelle im Schriftfeld je Blatt: jede freigegebene Revision (und `current`), die das Blatt
/// berührt, ergibt eine Zeile, älteste zuerst.
fn title_rows(st: &Store, current: Option<&Revision>) -> std::collections::BTreeMap<i64, Vec<ChangeRow>> {
    let mut out: std::collections::BTreeMap<i64, Vec<ChangeRow>> = std::collections::BTreeMap::new();
    let list: Vec<&Revision> = st.revisions.iter().filter(|r| r.frozen && current.map(|c| c.id != r.id).unwrap_or(true)).chain(current).collect();
    for r in list {
        let mut pages: Vec<i64> = r.changes.iter().filter(|c| !c.excluded && c.page > 0 && kind_of(&c.kind) != ChangeKind::PageRemoved).map(|c| c.page).collect();
        pages.sort();
        pages.dedup();
        for p in pages {
            if st.settings.sheet_page == Some(p) {
                continue;
            }
            let mine: Vec<&ChangeRec> = r.changes.iter().filter(|c| !c.excluded && c.page == p).collect();
            let what = if !r.title.trim().is_empty() {
                r.title.trim().to_string()
            } else if mine.len() > 1 {
                format!("{} Änderungen", mine.len())
            } else {
                mine[0].what.clone()
            };
            out.entry(p).or_default().push(ChangeRow { text: format!("{} – {}", r.index, what), date: short_date(&r.date), visa: initials(&r.author) });
        }
    }
    out
}

pub(crate) fn to_sheet(r: &Revision) -> SheetRevision {
    SheetRevision {
        index: r.index.clone(),
        date: r.date.clone(),
        author: r.author.clone(),
        title: r.title.clone(),
        lines: r.changes.iter().filter(|c| !c.excluded).map(|c| if c.page > 0 { format!("Blatt {}: {}", c.page, c.what) } else { c.what.clone() }).collect(),
    }
}

pub(crate) fn open_index(st: &Store) -> Option<usize> {
    st.revisions.iter().position(|r| !r.frozen)
}

fn info_of(st: Option<&Store>, available: bool, dir: Option<&Path>) -> RevInfo {
    let Some(st) = st else {
        return RevInfo {
            tracking: false,
            available,
            dir: dir.map(|d| d.display().to_string()),
            settings: RevSettings::default(),
            revisions: vec![],
            open: None,
            next_index: RevSettings::default().scheme().next("-"),
            current_index: String::new(),
            sheet_page: None,
            interrupted: false,
        };
    };
    let rows: Vec<RevRow> = st
        .revisions
        .iter()
        .map(|r| {
            let mut pages: Vec<i64> = r.changes.iter().filter(|c| !c.excluded && c.page > 0).map(|c| c.page).collect();
            pages.sort();
            pages.dedup();
            RevRow {
                id: r.id.clone(),
                index: r.index.clone(),
                date: r.date.clone(),
                author: r.author.clone(),
                title: r.title.clone(),
                status: r.status.clone(),
                frozen: r.frozen,
                changes: r.changes.iter().filter(|c| !c.excluded).count(),
                pages,
            }
        })
        .collect();
    let open = open_index(st).map(|i| st.revisions[i].id.clone());
    let last = st.revisions.last().map(|r| r.index.clone()).unwrap_or_else(|| st.settings.base_index.clone());
    let next_index = match open_index(st) {
        Some(i) => st.revisions[i].index.clone(),
        None => st.settings.scheme().next(&last),
    };
    let current_index = st.revisions.iter().rev().find(|r| r.frozen).map(|r| r.index.clone()).unwrap_or_default();
    RevInfo {
        tracking: true,
        available,
        dir: dir.map(|d| d.display().to_string()),
        settings: st.settings.clone(),
        revisions: rows,
        open,
        next_index,
        current_index,
        sheet_page: st.settings.sheet_page,
        interrupted: dir.map(|d| !rev_interrupted(d, Some(st)).is_empty()).unwrap_or(false),
    }
}

/// Kennzeichen im Sicherungsordner `<id>.vor~`: der Plattenstand ist vollständig gesichert (`alt=ja`/`alt=nein`: gab es
/// schon einen Stand unter dieser Id). Fehlt es, war die Sicherung unvollständig und die Schemadateien noch unberührt.
pub(crate) const REL_MARK: &str = "fertig.txt";

/// Ids der Revisionen mit Resten einer unterbrochenen Freigabe: ein Ordner `snapshots/<id>.vor~`, dessen Revision nicht
/// als freigegeben eingetragen ist. (Ist sie es, lief die Freigabe durch und nur das Aufräumen kam nicht mehr.)
pub(crate) fn rev_interrupted(dir: &Path, st: Option<&Store>) -> Vec<String> {
    let Some(st) = st else { return vec![] };
    let Ok(rd) = std::fs::read_dir(dir.join("snapshots")) else { return vec![] };
    let mut v: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".vor~").map(str::to_string))
        .filter(|id| !st.revisions.iter().any(|r| &r.id == id && r.frozen))
        .collect();
    v.sort();
    v
}

/// Sicherungen `<id>.vor~` abgeschlossener Freigaben (Revision ist freigegeben) wegräumen: harmlose Reste.
pub(crate) fn rev_clean_done(dir: &Path, st: &Store) {
    let Ok(rd) = std::fs::read_dir(dir.join("snapshots")) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if let Some(id) = name.strip_suffix(".vor~") {
            if e.path().is_dir() && st.revisions.iter().any(|r| r.id == id && r.frozen) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
}

impl Workspace {
    /// Ordner `<Name>.schemagpt` neben dem Schema (nur für Projekte).
    pub(crate) fn rev_dir(&self) -> Option<PathBuf> {
        self.session.as_ref()?.project()?;
        Some(msproject::locks::locks_path(self.path.as_ref()?).parent()?.to_path_buf())
    }

    pub(crate) fn rev_read(&self) -> Result<Option<Store>, String> {
        let Some(dir) = self.rev_dir() else { return Ok(None) };
        let path = dir.join("revisions.json");
        let text = std::fs::read_to_string(&path).or_else(|_| std::fs::read_to_string(path.with_extension("json.bak")));
        let Ok(text) = text else {
            // vorhanden, aber nicht lesbar (Virenscanner, Sperre): nicht als „läuft nicht“ behandeln, sonst überschreibt ein Neustart die Historie
            if path.exists() || path.with_extension("json.bak").exists() {
                return Err("Revisionsdatei ist gerade nicht lesbar. Bitte später erneut versuchen.".into());
            }
            return Ok(None);
        };
        serde_json::from_str::<Store>(&text).map(Some).map_err(|e| format!("Revisionsdatei nicht lesbar: {e} (Sicherung .bak prüfen)"))
    }

    /// Der Speicher; Fehler, wenn die Verwaltung nicht läuft.
    pub(crate) fn rev_store(&self) -> Result<Store, String> {
        if self.rev_dir().is_none() {
            return Err("Revisionen gibt es nur in Projekten (.ewf).".into());
        }
        self.rev_read()?.ok_or_else(|| "Die Revisionsverwaltung läuft noch nicht. Erst starten (Ausgangsstand sichern).".to_string())
    }

    pub(crate) fn rev_write(&self, st: &Store) -> Result<(), String> {
        let dir = self.rev_dir().ok_or("Revisionen gibt es nur in Projekten (.ewf).")?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("Revisionsordner nicht anlegbar: {e}"))?;
        let path = dir.join("revisions.json");
        let text = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp~");
        let bak = path.with_extension("json.bak");
        if path.exists() {
            let _ = std::fs::copy(&path, &bak);
        }
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("Revisionsdaten konnten nicht gespeichert werden: {e}"))
    }

    pub(crate) fn rev_guard(&self) -> Result<(), String> {
        if self.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        if self.rev_dir().is_none() {
            return Err("Revisionen gibt es nur in Projekten (.ewf).".into());
        }
        Ok(())
    }

    pub(crate) fn rev_out(&self, message: impl Into<String>, changed: Vec<i64>) -> RevOut {
        RevOut { message: message.into(), changed, info: self.revisions() }
    }

    /// Stand der Revisionen (liest `revisions.json`). Ein Lesefehler steht in `info` als nicht laufende Verwaltung.
    pub fn revisions(&self) -> RevInfo {
        let dir = self.rev_dir();
        let st = self.rev_read().ok().flatten();
        info_of(st.as_ref(), dir.is_some(), dir.as_deref())
    }

    /// Einträge einer Revision (Liste „Änderungen“).
    pub fn rev_entries(&self, id: &str) -> Vec<ChangeRec> {
        self.rev_read().ok().flatten().and_then(|s| s.revisions.into_iter().find(|r| r.id == id)).map(|r| r.changes).unwrap_or_default()
    }

    /// Einstellungen der Revisionen speichern (Verfahren, Stufen, Änderungsblatt, Schriftfeld, Wolken, Name).
    pub fn rev_settings_set(&mut self, settings: RevSettings) -> Result<RevOut, String> {
        self.rev_guard()?;
        let mut st = self.rev_store()?;
        if settings.statuses.is_empty() {
            return Err("Mindestens eine Stufe (die letzte gibt frei).".into());
        }
        st.settings = settings;
        self.rev_write(&st)?;
        Ok(self.rev_out("Einstellungen der Revisionen gespeichert.", vec![]))
    }

    /// Stand der Freigabe des Schemas als Ordner entpacken und öffnen.
    pub(crate) fn rev_old_project(&self, id: &str) -> Result<(Project, PathBuf), String> {
        let dir = self.rev_dir().ok_or("Revisionen gibt es nur in Projekten (.ewf).")?;
        let snap = dir.join("snapshots").join(id);
        let key = dir.to_string_lossy().bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
        let tmp = std::env::temp_dir().join(format!("schemagpt-rev-{key:x}-{id}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        extract_snapshot(&snap, &tmp).map_err(|e| format!("Stand {id} nicht lesbar: {e}"))?;
        match Project::open(&tmp) {
            Ok(p) => Ok((p, tmp)),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&tmp);
                Err(format!("Stand {id} nicht lesbar: {e}"))
            }
        }
    }

    /// Erste Revision: der heutige Stand wird der Ausgangsstand. Speichert dazu das Schema (der Stand wird von der
    /// Platte gesichert) und legt `revisions.json` und `snapshots/r001` an.
    pub fn rev_start(&mut self) -> Result<RevOut, String> {
        self.rev_guard()?;
        if self.rev_read()?.is_some() {
            return Err("Die Revisionsverwaltung läuft schon.".into());
        }
        self.save()?;
        let dir = self.rev_dir().expect("Projekt offen: rev_guard weiter oben");
        let mut st = Store { version: 1, ..Default::default() };
        let id = "r001".to_string();
        st.revisions.push(Revision {
            id: id.clone(),
            index: st.settings.base_index.clone(),
            date: msformat::session::today(),
            author: st.settings.author.clone(),
            title: "Ausgangsstand".into(),
            status: st.settings.statuses.last().cloned().unwrap_or_default(),
            frozen: true,
            changes: vec![],
        });
        let proj_dir = self.session.as_ref().and_then(|s| s.project()).map(|p| p.dir.clone()).ok_or("Revisionen gibt es nur in Projekten (.ewf).")?;
        write_snapshot(&proj_dir, &dir.join("snapshots").join(&id)).map_err(|e| format!("Ausgangsstand konnte nicht gesichert werden: {e}"))?;
        self.rev_write(&st)?;
        Ok(self.rev_out("Revisionsverwaltung gestartet: der aktuelle Stand ist der Ausgangsstand.", vec![]))
    }

    /// Neue Revision beginnen, mit Text (`title`, erscheint im Änderungsblatt und im Schriftfeld), Datum (Vorgabe heute,
    /// `JJJJ-MM-TT`) und Name (Vorgabe aus den Einstellungen). Ab jetzt werden Änderungen erfasst.
    pub fn rev_new(&mut self, title: &str, date: Option<&str>, author: Option<&str>) -> Result<RevOut, String> {
        self.rev_guard()?;
        let mut st = self.rev_store()?;
        if st.revisions.iter().any(|r| !r.frozen) {
            return Err("Es ist schon eine Revision offen. Erst freigeben.".into());
        }
        let last = st.revisions.last().map(|r| r.index.clone()).unwrap_or_else(|| st.settings.base_index.clone());
        let index = st.settings.scheme().next(&last);
        let n = st.revisions.len() + 1;
        let status = st.settings.statuses.first().cloned().unwrap_or_default();
        let date = date.map(str::trim).filter(|d| !d.is_empty()).map(str::to_string).unwrap_or_else(msformat::session::today);
        let author = author.map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).unwrap_or_else(|| st.settings.author.clone());
        st.revisions.push(Revision { id: format!("r{n:03}"), index: index.clone(), date, author, title: title.trim().to_string(), status, frozen: false, changes: vec![] });
        self.rev_write(&st)?;
        Ok(self.rev_out(format!("Revision {index} gestartet. Änderungen werden ab jetzt erfasst."), vec![]))
    }

    /// Letzte freigegebene Revision wieder öffnen („das gehört doch noch in Index A“).
    pub fn rev_reopen(&mut self) -> Result<RevOut, String> {
        self.rev_guard()?;
        let mut st = self.rev_store()?;
        if st.revisions.iter().any(|r| !r.frozen) {
            return Err("Es ist schon eine Revision offen.".into());
        }
        if st.revisions.len() < 2 {
            return Err("Der Ausgangsstand lässt sich nicht wieder öffnen.".into());
        }
        // Reste einer abgeschlossenen Freigabe dieser Revision sind keine unterbrochene Freigabe: jetzt wegräumen
        if let Some(dir) = self.rev_dir() {
            rev_clean_done(&dir, &st);
        }
        let stages = st.settings.statuses.clone();
        let n = st.revisions.len();
        let r = &mut st.revisions[n - 1];
        r.frozen = false;
        r.status = stages.get(stages.len().saturating_sub(2)).cloned().unwrap_or_default();
        let msg = format!("Revision {} wieder geöffnet: weiterarbeiten, dann erneut freigeben.", r.index);
        self.rev_write(&st)?;
        Ok(self.rev_out(msg, vec![]))
    }

    /// Nächste Stufe der offenen Revision (In Arbeit → Zur Prüfung …). Die letzte Stufe gibt frei: dafür `rev_release`.
    pub fn rev_advance(&mut self) -> Result<RevOut, String> {
        self.rev_guard()?;
        let mut st = self.rev_store()?;
        let i = open_index(&st).ok_or("Keine offene Revision.")?;
        let stages = st.settings.statuses.clone();
        let cur = stages.iter().position(|s| *s == st.revisions[i].status).unwrap_or(0);
        if cur + 1 >= stages.len() {
            return Err(format!("„{}“ ist die letzte Stufe: freigeben.", st.revisions[i].status));
        }
        st.revisions[i].status = stages[cur + 1].clone();
        let msg = format!("Revision {}: {}.", st.revisions[i].index, st.revisions[i].status);
        self.rev_write(&st)?;
        Ok(self.rev_out(msg, vec![]))
    }

    /// Änderungen der offenen Revision gegen den letzten freigegebenen Stand neu erfassen; Handeinträge,
    /// Ausnahmen und umformulierte Texte bleiben erhalten.
    pub(crate) fn rev_refresh_in(&mut self, st: &mut Store) -> Result<usize, String> {
        let i = open_index(st).ok_or("Keine offene Revision.")?;
        let base = st.revisions[..i].iter().rev().find(|r| r.frozen).map(|r| r.id.clone()).ok_or("Kein freigegebener Stand zum Vergleichen.")?;
        let (old, tmp) = self.rev_old_project(&base)?;
        let skip: Vec<i64> = st.settings.sheet_page.into_iter().collect();
        let r = self.session.as_mut().expect("Schema offen: rev_guard in jedem Revisionsbefehl").diff_against(&old, &skip);
        let _ = std::fs::remove_dir_all(&tmp);
        let fresh = r.map_err(|e| format!("Vergleich fehlgeschlagen: {e}"))?;
        let old_changes = std::mem::take(&mut st.revisions[i].changes);
        let mut merged: Vec<ChangeRec> = Vec::new();
        for c in fresh {
            let rec = ChangeRec {
                page: c.page,
                kind: c.kind.label().into(),
                what: c.what.clone(),
                key: c.key.clone(),
                new_box: c.new_box,
                old_box: c.old_box,
                manual: false,
                excluded: false,
                edited: false,
                new_objs: c.new_objs.clone(),
                old_objs: c.old_objs.clone(),
            };
            match old_changes.iter().find(|o| !o.manual && o.key == c.key) {
                Some(o) => merged.push(ChangeRec { what: if o.edited { o.what.clone() } else { rec.what.clone() }, excluded: o.excluded, edited: o.edited, ..rec }),
                None => merged.push(rec),
            }
        }
        merged.extend(old_changes.into_iter().filter(|o| o.manual));
        merged.sort_by(|a, b| a.page.cmp(&b.page).then(a.kind.cmp(&b.kind)).then(a.what.cmp(&b.what)));
        let n = merged.len();
        st.revisions[i].changes = merged;
        Ok(n)
    }

    /// Änderungsliste der offenen Revision aktualisieren (Vergleich mit dem letzten freigegebenen Stand).
    pub fn rev_refresh(&mut self) -> Result<RevOut, String> {
        self.rev_guard()?;
        let mut st = self.rev_store()?;
        let n = self.rev_refresh_in(&mut st)?;
        self.rev_write(&st)?;
        Ok(self.rev_out(format!("{n} Änderungen erfasst."), vec![]))
    }

    /// Änderung von Hand eintragen (Blatt 0 = allgemein), optional mit Bereich auf dem Blatt.
    pub fn rev_add_manual(&mut self, page: i64, text: &str, bbox: Option<[f64; 4]>) -> Result<RevOut, String> {
        self.rev_guard()?;
        let mut st = self.rev_store()?;
        let i = open_index(&st).ok_or("Keine offene Revision.")?;
        let text = text.trim();
        if text.is_empty() {
            return Err("Der Text der Änderung fehlt.".into());
        }
        if page > 0 && self.session.as_ref().and_then(|s| s.project()).and_then(|p| p.page_by_num(page)).is_none() {
            return Err(format!("Blatt {page} gibt es nicht."));
        }
        let n = st.revisions[i].changes.iter().filter(|c| c.manual).count();
        st.revisions[i].changes.push(ChangeRec {
            page,
            kind: "geändert".into(),
            what: text.to_string(),
            key: format!("{page}|manual|{n}"),
            new_box: bbox,
            old_box: None,
            manual: true,
            excluded: false,
            edited: true,
            new_objs: vec![],
            old_objs: vec![],
        });
        self.rev_write(&st)?;
        Ok(self.rev_out(format!("Änderung eingetragen{}.", if page > 0 { format!(" (Blatt {page})") } else { String::new() }), vec![]))
    }

    /// Revision ändern (Text, Datum, Name, Einträge), auch eine freigegebene. Ist das Änderungsblatt eingerichtet,
    /// wird es zusammen mit den Schriftfeldzeilen erneuert (ein Rückgängig-Schritt).
    pub fn rev_edit(&mut self, id: &str, edit: RevEdit) -> Result<RevOut, String> {
        self.rev_guard()?;
        let mut st = self.rev_store()?;
        {
            let r = st.revisions.iter_mut().find(|r| r.id == id).ok_or_else(|| format!("Revision „{id}“ gibt es nicht."))?;
            if let Some(t) = edit.title {
                r.title = t.trim().to_string();
            }
            if let Some(d) = edit.date {
                r.date = d.trim().to_string();
            }
            if let Some(a) = edit.author {
                r.author = a.trim().to_string();
            }
            if let Some(e) = edit.entries {
                r.changes = e;
            }
        }
        // erst das Schema im Speicher, dann einmal die Revisionsdatei: ein Fehler dazwischen lässt beides wie es war
        let mut touched = false;
        let mut sheet = false;
        self.checkpoint();
        let r: Result<(), String> = (|| {
            if st.settings.sheet_enabled && st.settings.sheet_page.is_some() {
                sheet = self.rev_regen_sheet(&mut st, None)?.is_some();
                touched |= sheet;
            }
            if self.rev_write_title_blocks(&st, None)? > 0 {
                touched = true;
            }
            Ok(())
        })();
        if let Err(e) = r {
            self.rollback();
            return Err(e);
        }
        if let Err(e) = self.rev_write(&st) {
            self.rollback();
            return Err(e);
        }
        if touched {
            self.touch_all();
        } else {
            self.drop_checkpoint();
        }
        let ch = if touched { all_pages(self) } else { vec![] };
        Ok(self.rev_out("Revision geändert, Änderungsblatt und Schriftfeld erneuert.", ch))
    }

    /// Schriftfeld: die Änderungen jedes Blatts in die Zeilen „Änderung / Datum / Visum“ eintragen (alle freigegebenen
    /// Revisionen, mit `include_open` auch die offene mit ihren bisher erfassten Änderungen). Blätter ohne Einträge
    /// bleiben, wie sie sind. Ein Rückgängig-Schritt; Liefert die Zahl der beschriebenen Blätter in der Meldung.
    pub fn rev_write_fields(&mut self, include_open: bool) -> Result<RevOut, String> {
        self.rev_guard()?;
        let mut st = self.rev_store()?;
        if include_open && open_index(&st).is_some() {
            self.rev_refresh_in(&mut st)?;
            self.rev_write(&st)?;
        }
        let cur = if include_open { open_index(&st).map(|i| st.revisions[i].clone()) } else { None };
        self.checkpoint();
        match self.rev_write_title_blocks_forced(&st, cur.as_ref()) {
            Ok(0) => {
                self.drop_checkpoint();
                Ok(self.rev_out("Schriftfeld: nichts einzutragen (keine Änderungen oder das Formular hat keine Änderungstabelle).", vec![]))
            }
            Ok(n) => {
                self.touch_all();
                let ch = all_pages(self);
                Ok(self.rev_out(format!("Schriftfeld: Änderungen auf {n} Blättern eingetragen."), ch))
            }
            Err(e) => {
                self.rollback();
                Err(e)
            }
        }
    }

    pub(crate) fn rev_write_title_blocks(&mut self, st: &Store, current: Option<&Revision>) -> Result<usize, String> {
        if !st.settings.title_block {
            return Ok(0);
        }
        self.rev_write_title_blocks_forced(st, current)
    }

    pub(crate) fn rev_write_title_blocks_forced(&mut self, st: &Store, current: Option<&Revision>) -> Result<usize, String> {
        let rows = title_rows(st, current);
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        let mut n = 0;
        for (page, r) in rows {
            if s.project().and_then(|p| p.page_by_num(page)).is_none() {
                continue;
            }
            if s.write_change_rows(page, &r).map_err(|e| format!("Schriftfeld Blatt {page}: {e}"))? > 0 {
                n += 1;
            }
        }
        Ok(n)
    }

    /// Die Vorlage für neue Blätter: Formular der Firma, sonst das erste `.ewp` der Formulare.
    pub fn default_form(&self) -> Option<PathBuf> {
        if let Some(f) = msproject::firma::CompanyProfile::load(&crate::docs::projdata::company_dir()).and_then(|c| c.form).filter(|f| f.exists()) {
            return Some(f);
        }
        self.forms()
            .into_iter()
            .map(|f| PathBuf::from(f.path))
            .find(|p| p.extension().map(|e| e.eq_ignore_ascii_case("ewp")).unwrap_or(false))
            // ohne Formularordner (z.B. ohne Grundsymbole) das eigene Formular im Firmenordner
            .or_else(|| msproject::forms::ensure_default(&crate::docs::projdata::company_dir().join("Formulare")).ok())
    }

    /// Änderungsblatt aus allen freigegebenen Revisionen (und `current`) schreiben; merkt sich die Blattnummer.
    pub(crate) fn rev_regen_sheet(&mut self, st: &mut Store, current: Option<Revision>) -> Result<Option<i64>, String> {
        let num = match st.settings.sheet_page {
            Some(n) => n,
            None => {
                let nums = all_pages(self);
                let mut n = nums.get(1).copied().unwrap_or_else(|| nums.first().copied().unwrap_or(0)) + 1;
                while nums.contains(&n) {
                    n += 1;
                }
                n
            }
        };
        let form = self.default_form().ok_or("Kein Formular für das Änderungsblatt gefunden (Ordner „Formulare“ neben den Symbolen).")?;
        let mut list: Vec<SheetRevision> = st.revisions.iter().filter(|r| r.frozen && current.as_ref().map(|c| c.id != r.id).unwrap_or(true)).map(to_sheet).collect();
        if let Some(mut cur) = current {
            cur.status.clear();
            list.push(to_sheet(&cur));
        }
        list.reverse();
        let title = st.settings.sheet_title.clone();
        self.session
            .as_mut()
            .expect("Schema offen: rev_guard in jedem Revisionsbefehl")
            .write_revision_sheet(num, &title, &list, &form)
            .map_err(|e| format!("Änderungsblatt konnte nicht erzeugt werden: {e}"))?;
        st.settings.sheet_page = Some(num);
        Ok(Some(num))
    }
}

fn rev_result(w: &Workspace, r: Result<RevOut, String>) -> CommandOut {
    match r {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// Revisionen als Befehl (Befehlszeile, KI; kein Menüband-Befehl). `arg`: `aktion` (oder der erste Teil ohne `=`):
/// ohne Aktion die Liste als Meldung; `wiederherstellen` (unterbrochene Freigabe zurücknehmen); `start` (Verwaltung beginnen); `neu` mit `text=…;datum=JJJJ-MM-TT;name=…`
/// (startet die Verwaltung bei Bedarf); `aktualisieren`; `weiter` (nächste Stufe); `freigeben`; `öffnen` (letzte wieder
/// öffnen); `schriftfeld` (Änderungen ins Schriftfeld, `offen=ja` mit der offenen Revision); `manuell` mit
/// `blatt=12;text=…`; `ändern` mit `id=r002;text=…;datum=…;name=…`.
pub fn revision(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).map(str::to_lowercase).or_else(|| args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.to_lowercase())).unwrap_or_default();
    let text = get(&args, &["text", "titel", "beschreibung"]).unwrap_or("");
    let date = get(&args, &["datum", "date"]);
    let name = get(&args, &["name", "bearbeiter", "autor"]);
    match action.as_str() {
        "" | "lesen" | "liste" => {
            let i = w.revisions();
            if !i.available {
                return out(w, false, "Revisionen gibt es nur in Projekten (.ewf).", vec![]);
            }
            if !i.tracking {
                return out(w, true, "Revisionsverwaltung läuft noch nicht (Aktion „start“ oder „neu“).", vec![]);
            }
            let list: Vec<String> = i
                .revisions
                .iter()
                .rev()
                .take(6)
                .map(|r| {
                    format!(
                        "{} {} {}{}{}",
                        r.index,
                        r.date,
                        r.author,
                        if r.title.is_empty() { String::new() } else { format!(" „{}“", r.title) },
                        if r.frozen { String::new() } else { format!(" [{}, {} Änderungen]", r.status, r.changes) }
                    )
                })
                .collect();
            let hint = if i.interrupted { ". ACHTUNG: eine Freigabe wurde unterbrochen, Stand wiederherstellen mit „revision aktion=wiederherstellen“" } else { "" };
            out(w, true, format!("Revisionen (Stand {}): {}{hint}", if i.current_index.is_empty() { "-" } else { &i.current_index }, list.join("; ")), vec![])
        }
        "start" => {
            let r = w.rev_start();
            rev_result(w, r)
        }
        "neu" | "new" => {
            let started = w.rev_read().ok().flatten().is_none();
            if started {
                if let Err(e) = w.rev_start() {
                    return out(w, false, e, vec![]);
                }
            }
            let r = w.rev_new(text, date, name);
            let mut o = rev_result(w, r);
            if started && o.ok {
                o.message = format!("Revisionsverwaltung gestartet (Schema gespeichert, Ausgangsstand gesichert). {}", o.message);
            }
            o
        }
        "aktualisieren" | "refresh" => {
            let r = w.rev_refresh();
            rev_result(w, r)
        }
        "weiter" | "stufe" => {
            let r = w.rev_advance();
            rev_result(w, r)
        }
        "freigeben" | "release" => {
            let r = w.rev_release();
            rev_result(w, r)
        }
        "wiederherstellen" | "recover" => {
            let r = w.rev_recover();
            rev_result(w, r)
        }
        "öffnen" | "oeffnen" | "reopen" => {
            let r = w.rev_reopen();
            rev_result(w, r)
        }
        "schriftfeld" | "schriftfelder" => {
            let open = get(&args, &["offen", "mit_offener"]).map(|v| matches!(v.to_lowercase().as_str(), "ja" | "j" | "1" | "true")).unwrap_or(false);
            let r = w.rev_write_fields(open);
            rev_result(w, r)
        }
        "manuell" | "eintrag" => {
            let page = match get(&args, &["blatt", "seite", "page"]).map(|b| b.parse::<i64>()) {
                Some(Ok(n)) => n,
                Some(Err(_)) => return out(w, false, "Blatt: eine Zahl.", vec![]),
                None => 0,
            };
            let r = w.rev_add_manual(page, text, None);
            rev_result(w, r)
        }
        "ändern" | "aendern" | "edit" => {
            let id = match get(&args, &["id"]) {
                Some(i) => i.to_string(),
                None => match w.rev_read().ok().flatten().and_then(|s| s.revisions.last().map(|r| r.id.clone())) {
                    Some(i) => i,
                    None => return out(w, false, "Keine Revision.", vec![]),
                },
            };
            let edit = RevEdit { title: get(&args, &["text", "titel", "beschreibung"]).map(str::to_string), date: date.map(str::to_string), author: name.map(str::to_string), entries: None };
            let r = w.rev_edit(&id, edit);
            rev_result(w, r)
        }
        other => out(w, false, format!("Unbekannte Revisions-Aktion „{other}“: start, neu, aktualisieren, weiter, freigeben, wiederherstellen, öffnen, schriftfeld, manuell, ändern."), vec![]),
    }
}
