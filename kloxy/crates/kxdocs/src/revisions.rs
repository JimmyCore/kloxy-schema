//! Revisions: the change history of a project. The data lives beside the schema in `<name>.schemagpt/`
//! (`revisions.json` with a `.bak`, `snapshots/<id>/` with packed copies of the released states). In the schema itself
//! go only the sheet index, the change sheet, the change rows of the title block and, if wanted, revision clouds.
//!
//! [`RevisionFolder`] reads and writes the store and its snapshots; the functions on a [`Session`] write the change
//! sheet, title blocks and the release into the open schema. Undo steps, saving and the answer to the UI belong to the
//! caller.

use kxewf::project::Project;
use kxewf::revision::{extract_snapshot, restore_snapshot, write_snapshot, ChangeKind, IndexScheme, SheetRevision};
use kxewf::session::titleblock::ChangeRow;
use kxewf::session::Session;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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

pub fn to_sheet(r: &Revision) -> SheetRevision {
    SheetRevision {
        index: r.index.clone(),
        date: r.date.clone(),
        author: r.author.clone(),
        title: r.title.clone(),
        lines: r.changes.iter().filter(|c| !c.excluded).map(|c| if c.page > 0 { format!("Blatt {}: {}", c.page, c.what) } else { c.what.clone() }).collect(),
    }
}

pub fn open_index(st: &Store) -> Option<usize> {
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
pub const REL_MARK: &str = "fertig.txt";

/// Ids der Revisionen mit Resten einer unterbrochenen Freigabe: ein Ordner `snapshots/<id>.vor~`, dessen Revision nicht
/// als freigegeben eingetragen ist. (Ist sie es, lief die Freigabe durch und nur das Aufräumen kam nicht mehr.)
pub fn rev_interrupted(dir: &Path, st: Option<&Store>) -> Vec<String> {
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
pub fn rev_clean_done(dir: &Path, st: &Store) {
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

/// Answer when the schema is not a project.
pub const NOT_A_PROJECT: &str = "Revisionen gibt es nur in Projekten (.ewf).";
const STORE_FILE: &str = "revisions.json";

impl RevInfo {
    /// Revisions are not possible here (no project).
    pub fn unavailable() -> RevInfo {
        info_of(None, false, None)
    }
}

/// The revision folder of a project: the store, its backup and the snapshots of released states.
#[derive(Clone, Debug)]
pub struct RevisionFolder {
    dir: PathBuf,
}

impl RevisionFolder {
    pub fn new(dir: PathBuf) -> Self {
        RevisionFolder { dir }
    }

    /// The folder beside the project file `schema` (`<name>.schemagpt`).
    pub fn beside(schema: &Path) -> Option<Self> {
        Some(RevisionFolder::new(kxsdk::editing::locks::locks_path(schema).parent()?.to_path_buf()))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn snapshots(&self) -> PathBuf {
        self.dir.join("snapshots")
    }

    /// The store, `None` while revisions are not started. A store that exists but cannot be read is an error, so a
    /// restart never overwrites the history.
    pub fn read(&self) -> Result<Option<Store>, String> {
        let path = self.dir.join(STORE_FILE);
        let text = std::fs::read_to_string(&path).or_else(|_| std::fs::read_to_string(path.with_extension("json.bak")));
        let Ok(text) = text else {
            if path.exists() || path.with_extension("json.bak").exists() {
                return Err("Revisionsdatei ist gerade nicht lesbar. Bitte später erneut versuchen.".into());
            }
            return Ok(None);
        };
        serde_json::from_str::<Store>(&text).map(Some).map_err(|e| format!("Revisionsdatei nicht lesbar: {e} (Sicherung .bak prüfen)"))
    }

    /// The store; an error while revisions are not started.
    pub fn store(&self) -> Result<Store, String> {
        self.read()?.ok_or_else(|| "Die Revisionsverwaltung läuft noch nicht. Erst starten (Ausgangsstand sichern).".to_string())
    }

    /// Writes the store through a temporary file and keeps the previous one as `.bak`.
    pub fn write(&self, st: &Store) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("Revisionsordner nicht anlegbar: {e}"))?;
        let path = self.dir.join(STORE_FILE);
        let text = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp~");
        let bak = path.with_extension("json.bak");
        if path.exists() {
            let _ = std::fs::copy(&path, &bak);
        }
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("Revisionsdaten konnten nicht gespeichert werden: {e}"))
    }

    /// State of the revisions; a store that cannot be read counts as not started.
    pub fn info(&self) -> RevInfo {
        let st = self.read().ok().flatten();
        info_of(st.as_ref(), true, Some(&self.dir))
    }

    /// Entries of one revision (list "Änderungen").
    pub fn entries(&self, id: &str) -> Vec<ChangeRec> {
        self.read().ok().flatten().and_then(|s| s.revisions.into_iter().find(|r| r.id == id)).map(|r| r.changes).unwrap_or_default()
    }

    /// Unpacks the released state `id` into a temporary folder and opens it; the caller removes the folder.
    pub fn old_project(&self, id: &str) -> Result<(Project, PathBuf), String> {
        let snap = self.snapshots().join(id);
        let key = self.dir.to_string_lossy().bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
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

    /// First revision: the project as saved in `project_dir` becomes the base state `r001`.
    pub fn start(&self, project_dir: &Path) -> Result<(), String> {
        if self.read()?.is_some() {
            return Err("Die Revisionsverwaltung läuft schon.".into());
        }
        let mut st = Store { version: 1, ..Default::default() };
        let id = "r001".to_string();
        st.revisions.push(Revision {
            id: id.clone(),
            index: st.settings.base_index.clone(),
            date: kxewf::session::today(),
            author: st.settings.author.clone(),
            title: "Ausgangsstand".into(),
            status: st.settings.statuses.last().cloned().unwrap_or_default(),
            frozen: true,
            changes: vec![],
        });
        write_snapshot(project_dir, &self.snapshots().join(&id)).map_err(|e| format!("Ausgangsstand konnte nicht gesichert werden: {e}"))?;
        self.write(&st)
    }

    /// Saves the settings (procedure, stages, change sheet, title block, clouds, name).
    pub fn set_settings(&self, settings: RevSettings) -> Result<(), String> {
        let mut st = self.store()?;
        if settings.statuses.is_empty() {
            return Err("Mindestens eine Stufe (die letzte gibt frei).".into());
        }
        st.settings = settings;
        self.write(&st)
    }

    /// Begins a new revision with text, date (default today, `YYYY-MM-DD`) and name (default from the settings);
    /// returns its index.
    pub fn begin(&self, title: &str, date: Option<&str>, author: Option<&str>) -> Result<String, String> {
        let mut st = self.store()?;
        if st.revisions.iter().any(|r| !r.frozen) {
            return Err("Es ist schon eine Revision offen. Erst freigeben.".into());
        }
        let last = st.revisions.last().map(|r| r.index.clone()).unwrap_or_else(|| st.settings.base_index.clone());
        let index = st.settings.scheme().next(&last);
        let n = st.revisions.len() + 1;
        let status = st.settings.statuses.first().cloned().unwrap_or_default();
        let date = date.map(str::trim).filter(|d| !d.is_empty()).map(str::to_string).unwrap_or_else(kxewf::session::today);
        let author = author.map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).unwrap_or_else(|| st.settings.author.clone());
        st.revisions.push(Revision { id: format!("r{n:03}"), index: index.clone(), date, author, title: title.trim().to_string(), status, frozen: false, changes: vec![] });
        self.write(&st)?;
        Ok(index)
    }

    /// Opens the last released revision again; returns its index.
    pub fn reopen(&self) -> Result<String, String> {
        let mut st = self.store()?;
        if st.revisions.iter().any(|r| !r.frozen) {
            return Err("Es ist schon eine Revision offen.".into());
        }
        if st.revisions.len() < 2 {
            return Err("Der Ausgangsstand lässt sich nicht wieder öffnen.".into());
        }
        // leftovers of a finished release of this revision are not an interrupted release: clear them now
        rev_clean_done(&self.dir, &st);
        let stages = st.settings.statuses.clone();
        let n = st.revisions.len();
        let r = &mut st.revisions[n - 1];
        r.frozen = false;
        r.status = stages.get(stages.len().saturating_sub(2)).cloned().unwrap_or_default();
        let index = r.index.clone();
        self.write(&st)?;
        Ok(index)
    }

    /// Moves the open revision to its next stage; returns (index, new stage). The last stage releases (`release_…`).
    pub fn advance(&self) -> Result<(String, String), String> {
        let mut st = self.store()?;
        let i = open_index(&st).ok_or("Keine offene Revision.")?;
        let stages = st.settings.statuses.clone();
        let cur = stages.iter().position(|s| *s == st.revisions[i].status).unwrap_or(0);
        if cur + 1 >= stages.len() {
            return Err(format!("„{}“ ist die letzte Stufe: freigeben.", st.revisions[i].status));
        }
        st.revisions[i].status = stages[cur + 1].clone();
        let out = (st.revisions[i].index.clone(), st.revisions[i].status.clone());
        self.write(&st)?;
        Ok(out)
    }

    /// Records the changes of the open revision again against the last released state; manual entries, exclusions
    /// and reworded texts stay. Returns the number of changes.
    pub fn refresh_in(&self, s: &mut Session, st: &mut Store) -> Result<usize, String> {
        let i = open_index(st).ok_or("Keine offene Revision.")?;
        let base = st.revisions[..i].iter().rev().find(|r| r.frozen).map(|r| r.id.clone()).ok_or("Kein freigegebener Stand zum Vergleichen.")?;
        let (old, tmp) = self.old_project(&base)?;
        let skip: Vec<i64> = st.settings.sheet_page.into_iter().collect();
        let r = s.diff_against(&old, &skip);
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

    /// Adds a change by hand (sheet 0 = general), optionally with an area on the sheet.
    pub fn add_manual(&self, s: &Session, page: i64, text: &str, bbox: Option<[f64; 4]>) -> Result<(), String> {
        let mut st = self.store()?;
        let i = open_index(&st).ok_or("Keine offene Revision.")?;
        let text = text.trim();
        if text.is_empty() {
            return Err("Der Text der Änderung fehlt.".into());
        }
        if page > 0 && s.project().and_then(|p| p.page_by_num(page)).is_none() {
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
        self.write(&st)
    }

    /// Clears what finished releases left and refuses when an earlier release was interrupted.
    pub fn release_ready(&self, st: &Store) -> Result<(), String> {
        rev_clean_done(&self.dir, st);
        let stale = rev_interrupted(&self.dir, Some(st));
        if stale.is_empty() {
            return Ok(());
        }
        Err(format!(
            "Eine frühere Freigabe ({}) wurde unterbrochen: in snapshots/ liegen noch Reste mit dem Stand vor der Freigabe. Stand wiederherstellen? Befehl „revision aktion=wiederherstellen“ spielt ihn zurück und räumt auf; danach lässt sich neu freigeben. Nichts wurde verändert.",
            stale.join(", ")
        ))
    }

    /// Backs up the schema files of `project_dir` before releasing revision `id`; nothing else is touched yet. The mark
    /// file comes last: only with it the backup counts.
    pub fn release_begin(&self, id: &str, project_dir: &Path) -> Result<ReleaseFiles, String> {
        let snaps = self.snapshots();
        let f = ReleaseFiles {
            fin: snaps.join(id),
            backup: snaps.join(format!("{id}.vor~")),
            staging: snaps.join(format!("{id}.neu~")),
            keep: snaps.join(format!("{id}.alt~")),
            project_dir: project_dir.to_path_buf(),
            had_old: false,
            swapped: false,
            id: id.to_string(),
        };
        // leftovers of an aborted run: an old state moved aside comes back when the new one was never finished
        if f.keep.exists() && !f.fin.exists() {
            let _ = std::fs::rename(&f.keep, &f.fin);
        }
        for d in [&f.backup, &f.staging, &f.keep] {
            let _ = std::fs::remove_dir_all(d);
        }
        let had_old = f.fin.is_dir();
        if let Err(e) = write_snapshot(project_dir, &f.backup).and_then(|_| std::fs::write(f.backup.join(REL_MARK), if had_old { "alt=ja" } else { "alt=nein" })) {
            let _ = std::fs::remove_dir_all(&f.backup);
            return Err(format!("Der Stand auf der Platte konnte nicht gesichert werden – nichts geändert: {e}"));
        }
        Ok(ReleaseFiles { had_old, ..f })
    }

    /// Takes back an interrupted release (crash): the schema files before the release come back from
    /// `snapshots/<id>.vor~`, a half swapped state is swapped back, the leftovers go. Returns the revision ids and the
    /// number of schema files restored; the caller reloads the schema. When restoring fails, the leftovers stay.
    pub fn recover(&self, st: &Store, project_dir: &Path) -> Result<(Vec<String>, usize), String> {
        rev_clean_done(&self.dir, st);
        let ids = rev_interrupted(&self.dir, Some(st));
        if ids.is_empty() {
            return Err("Keine unterbrochene Freigabe: nichts wiederherzustellen.".into());
        }
        let snaps = self.snapshots();
        let mut files = 0;
        let mut notes: Vec<String> = Vec::new();
        for id in &ids {
            let (fin, backup, staging, keep) = (snaps.join(id), snaps.join(format!("{id}.vor~")), snaps.join(format!("{id}.neu~")), snaps.join(format!("{id}.alt~")));
            match std::fs::read_to_string(backup.join(REL_MARK)) {
                // backup incomplete: the release never got past step 1, the schema files are untouched
                Err(_) => {
                    if keep.is_dir() && !fin.exists() {
                        let _ = std::fs::rename(&keep, &fin);
                    }
                }
                Ok(mark) => {
                    files += restore_snapshot(&backup, project_dir)
                        .map_err(|e| format!("Der Stand vor der Freigabe {id} konnte nicht zurückgespielt werden: {e}. Die Reste in snapshots/{id}.vor~ bleiben erhalten."))?;
                    if keep.is_dir() {
                        // the new state was already in place and the old one aside: swap back
                        let _ = std::fs::remove_dir_all(&fin);
                        if let Err(e) = std::fs::rename(&keep, &fin) {
                            notes.push(format!("alter Stand {id} nicht zurückgetauscht: {e}"));
                        }
                    } else if !mark.contains("alt=ja") {
                        // there was no state under this id: a half placed new one goes
                        let _ = std::fs::remove_dir_all(&fin);
                    }
                }
            }
            let _ = std::fs::remove_dir_all(&staging);
            let _ = std::fs::remove_dir_all(&backup);
        }
        if !notes.is_empty() {
            return Err(format!("Zurückgespielt, aber unvollständig aufgeräumt: {}", notes.join("; ")));
        }
        Ok((ids, files))
    }
}

/// The files of one release on disk: the backup of the schema files, the new state staged, the old state kept aside
/// until the end. Made by [`RevisionFolder::release_begin`].
pub struct ReleaseFiles {
    id: String,
    fin: PathBuf,
    backup: PathBuf,
    staging: PathBuf,
    keep: PathBuf,
    project_dir: PathBuf,
    had_old: bool,
    swapped: bool,
}

impl ReleaseFiles {
    /// Saves the project's new state (already saved to disk by the caller) beside the old one and swaps it in.
    pub fn swap_in(&mut self) -> Result<(), String> {
        write_snapshot(&self.project_dir, &self.staging).map_err(|e| format!("Stand konnte nicht gesichert werden – Revision bleibt offen: {e}"))?;
        if self.had_old {
            std::fs::rename(&self.fin, &self.keep).map_err(|e| format!("Alter Stand konnte nicht ausgelagert werden: {e}"))?;
        }
        self.swapped = true;
        std::fs::rename(&self.staging, &self.fin).map_err(|e| format!("Neuer Stand konnte nicht eingesetzt werden: {e}"))
    }

    /// The release went through: the backup and the old state go.
    pub fn finish(self) {
        let _ = std::fs::remove_dir_all(&self.keep);
        let _ = std::fs::remove_dir_all(&self.backup);
    }

    /// Nothing on disk changed yet (preparing failed): only the backup goes.
    pub fn discard(self) {
        let _ = std::fs::remove_dir_all(&self.backup);
    }

    /// Puts the disk back: the new state goes, the old one returns, the schema files come back from the backup.
    /// Returns what could not be put back.
    pub fn undo(self) -> Vec<String> {
        let mut notes: Vec<String> = Vec::new();
        let _ = std::fs::remove_dir_all(&self.staging);
        if self.swapped {
            let _ = std::fs::remove_dir_all(&self.fin);
            if self.had_old {
                if let Err(e) = std::fs::rename(&self.keep, &self.fin) {
                    notes.push(format!("alter Stand {} nicht zurückgetauscht: {e}", self.id));
                }
            }
        } else if self.had_old && !self.fin.exists() && self.keep.exists() {
            let _ = std::fs::rename(&self.keep, &self.fin);
        }
        if let Err(e) = restore_snapshot(&self.backup, &self.project_dir) {
            notes.push(format!("Schemadateien nicht zurückgesetzt: {e}"));
        }
        let _ = std::fs::remove_dir_all(&self.backup);
        notes
    }
}

/// Applies an edit (text, date, name, entries) to revision `id`, also a released one.
pub fn apply_edit(st: &mut Store, id: &str, edit: RevEdit) -> Result<(), String> {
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
    Ok(())
}

/// Writes the change rows ("Änderung / Datum / Visum") of every released revision (and `current`) into the title block
/// of each sheet they touch, when the settings ask for it. Returns the number of sheets written.
pub fn write_title_blocks(s: &mut Session, st: &Store, current: Option<&Revision>) -> Result<usize, String> {
    if !st.settings.title_block {
        return Ok(0);
    }
    write_title_blocks_forced(s, st, current)
}

/// As [`write_title_blocks`], also when the settings do not ask for it.
pub fn write_title_blocks_forced(s: &mut Session, st: &Store, current: Option<&Revision>) -> Result<usize, String> {
    let rows = title_rows(st, current);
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

fn page_nums(s: &Session) -> Vec<i64> {
    s.page_list().into_iter().map(|p| p.0).collect()
}

/// Writes the change sheet from all released revisions (and `current`) on `form`; remembers its number in the
/// settings and returns it.
pub fn regen_sheet(s: &mut Session, st: &mut Store, current: Option<Revision>, form: &Path) -> Result<i64, String> {
    let num = match st.settings.sheet_page {
        Some(n) => n,
        None => {
            let nums = page_nums(s);
            let mut n = nums.get(1).copied().unwrap_or_else(|| nums.first().copied().unwrap_or(0)) + 1;
            while nums.contains(&n) {
                n += 1;
            }
            n
        }
    };
    let mut list: Vec<SheetRevision> = st.revisions.iter().filter(|r| r.frozen && current.as_ref().map(|c| c.id != r.id).unwrap_or(true)).map(to_sheet).collect();
    if let Some(mut cur) = current {
        cur.status.clear();
        list.push(to_sheet(&cur));
    }
    list.reverse();
    let title = st.settings.sheet_title.clone();
    s.write_revision_sheet(num, &title, &list, form).map_err(|e| format!("Änderungsblatt konnte nicht erzeugt werden: {e}"))?;
    st.settings.sheet_page = Some(num);
    Ok(num)
}

/// What a prepared release wrote into the schema.
#[derive(Clone, Copy, Debug, Default)]
pub struct Prepared {
    /// sheets with the new index
    pub pages: usize,
    /// title blocks written
    pub title_blocks: usize,
    pub clouds: usize,
}

/// Prepares releasing revision `i` in the schema in memory: index on the sheets, change sheet (on `form`), clouds
/// around the changes, title block rows. Writes nothing to disk.
pub fn release_prepare(s: &mut Session, st: &mut Store, i: usize, form: Option<&Path>) -> Result<Prepared, String> {
    let rev = st.revisions[i].clone();
    let used: Vec<&ChangeRec> = rev.changes.iter().filter(|c| !c.excluded).collect();
    let all = page_nums(s);
    let pages: Vec<i64> = if st.settings.index_changed_only { all.iter().copied().filter(|n| used.iter().any(|c| c.page == *n)).collect() } else { all.clone() };
    for n in &pages {
        if let Some(mut ps) = s.page_settings(*n) {
            ps.idx = rev.index.clone();
            s.set_page_settings(*n, &ps);
        }
    }
    if st.settings.sheet_enabled {
        let form = form.ok_or(NO_FORM)?;
        regen_sheet(s, st, Some(rev.clone()), form)?;
    }
    // clouds around the changes; those of the last revision go
    let mut clouds = 0;
    if st.settings.clouds {
        for n in &all {
            s.remove_revision_clouds(*n);
        }
        for c in used.iter().filter(|c| c.page > 0) {
            let Some(b) = c.new_box else { continue };
            if st.settings.sheet_page == Some(c.page) {
                continue;
            }
            if s.add_revision_cloud(c.page, [b[0] - 5.0, b[1] - 5.0, b[2] + 5.0, b[3] + 5.0]).is_some() {
                clouds += 1;
            }
        }
    }
    let mut cur = rev.clone();
    cur.date = kxewf::session::today();
    let title_blocks = write_title_blocks(s, st, Some(&cur))?;
    Ok(Prepared { pages: pages.len(), title_blocks, clouds })
}

/// Answer when no form for the change sheet is found.
pub const NO_FORM: &str = "Kein Formular für das Änderungsblatt gefunden (Ordner „Formulare“ neben den Symbolen).";
