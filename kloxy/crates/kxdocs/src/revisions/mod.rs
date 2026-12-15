//! Revisions: the change history of a project. The data lives beside the schema in `<name>.kx/` (`<name>.kxs.kx/` for a
//! kloxy schematic): `revisions.json` with a `.bak`, `snapshots/<id>/` with packed copies of the released states. In the schema itself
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

mod folder;
pub mod kloxy;
mod schematic;

pub use folder::*;
pub use schematic::*;

/// Settings of the revision management (in the store's `settings`).
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct RevSettings {
    /// "letters" | "numbers" | "list"
    pub scheme: String,
    pub width: usize,
    /// separated by commas, for "list"
    pub list: String,
    /// stages of a revision; the last one releases (freezes)
    pub statuses: Vec<String>,
    /// index of the first state ("-" = nothing released yet)
    pub base_index: String,
    /// only pages with changes get the new index (else all)
    pub index_changed_only: bool,
    pub sheet_enabled: bool,
    /// write changes into the rows "Änderung / Datum / Visum" of the title block
    pub title_block: bool,
    /// draw revision clouds around the changes when releasing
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

/// The format of the schematic a revision folder belongs to: what its snapshots hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// the sheets and `main.ewm` of an EWF project
    Ewf,
    /// the files of a kloxy schematic folder
    Kloxy,
}

/// One entry of the change list of a revision.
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
    /// taken out of the table (stays in the list, grey)
    #[serde(default)]
    pub excluded: bool,
    /// reworded by hand: not overwritten when updating
    #[serde(default)]
    pub edited: bool,
    /// objects of the change on the current / old page (for colouring), valid only for the open revision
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
    /// the check the release ran, with the reason when a red gate was passed; none = no check ran
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<kxmodel::pipeline::Report>,
}

/// Content of `revisions.json`.
#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Store {
    pub version: u32,
    pub settings: RevSettings,
    pub revisions: Vec<Revision>,
}

/// One row of the revision list.
#[derive(Serialize, Clone, Debug)]
pub struct RevRow {
    pub id: String,
    pub index: String,
    pub date: String,
    pub author: String,
    pub title: String,
    pub status: String,
    pub frozen: bool,
    /// number of entries without the excluded ones
    pub changes: usize,
    pub pages: Vec<i64>,
}

/// State of the revisions for the UI.
#[derive(Serialize, Clone, Debug)]
pub struct RevInfo {
    /// revision management is running (there is a `revisions.json`)
    pub tracking: bool,
    /// revisions exist only in projects (.ewf)
    pub available: bool,
    pub dir: Option<String>,
    pub settings: RevSettings,
    /// oldest first
    pub revisions: Vec<RevRow>,
    /// id of the open (not yet released) revision
    pub open: Option<String>,
    /// index of the next revision (or of the open one)
    pub next_index: String,
    /// index of the last released state
    pub current_index: String,
    /// change page of the project
    pub sheet_page: Option<i64>,
    /// a release was interrupted (crash): leftovers in `snapshots/`, a new release is blocked until `rev_recover` ran
    pub interrupted: bool,
}

/// Result of a change to the revisions.
#[derive(Serialize, Clone, Debug)]
pub struct RevOut {
    pub message: String,
    pub changed: Vec<i64>,
    pub info: RevInfo,
}

/// Editing a revision (the dialog "Revision ändern").
#[derive(Clone, Deserialize, Debug, Default)]
pub struct RevEdit {
    pub title: Option<String>,
    pub date: Option<String>,
    pub author: Option<String>,
    /// replaces the entries (also those of a released revision)
    pub entries: Option<Vec<ChangeRec>>,
}

/// The entry of the list for a change `c` found by comparing two states.
pub fn rec_of(c: &kxewf::revision::Change) -> ChangeRec {
    ChangeRec {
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
    }
}

/// The list of an open revision after a new comparison: what was found, with the exclusions and reworded texts the
/// old list had for the same change, and the manual entries as they were. Ordered by sheet, kind and text.
pub fn merged_changes(old: &[ChangeRec], fresh: Vec<ChangeRec>) -> Vec<ChangeRec> {
    let mut merged: Vec<ChangeRec> = fresh
        .into_iter()
        .map(|rec| match old.iter().find(|o| !o.manual && o.key == rec.key) {
            Some(o) => ChangeRec { what: if o.edited { o.what.clone() } else { rec.what.clone() }, excluded: o.excluded, edited: o.edited, ..rec },
            None => rec,
        })
        .collect();
    merged.extend(old.iter().filter(|o| o.manual).cloned());
    merged.sort_by(|a, b| a.page.cmp(&b.page).then(a.kind.cmp(&b.kind)).then(a.what.cmp(&b.what)));
    merged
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

/// Rows of the change table in the title block per page: every released revision (and `current`) that touches the
/// page gives one row, oldest first.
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

/// Mark in the backup folder `<id>.vor~`: the state on disk is fully backed up (`alt=ja`/`alt=nein`: whether there
/// already was a state under this id). Without it the backup was incomplete and the schematic files are untouched.
pub const REL_MARK: &str = "fertig.txt";

/// Ids of the revisions with leftovers of an interrupted release: a folder `snapshots/<id>.vor~` whose revision is not
/// recorded as released. (If it is, the release went through and only the clean-up did not happen.)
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

/// Removes backups `<id>.vor~` of finished releases (the revision is released): harmless leftovers.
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
pub const NOT_A_PROJECT: &str = "Revisionen gibt es nur in einem Schema, nicht im Einzelblatt.";
const STORE_FILE: &str = "revisions.json";

impl RevInfo {
    /// Revisions are not possible here (no project).
    pub fn unavailable() -> RevInfo {
        info_of(None, false, None)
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
