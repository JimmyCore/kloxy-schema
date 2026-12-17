//! Reading the EWF project again after it was changed outside (in MacSchema): what changed only there is taken into the
//! twin, what changed only in the twin stays, and a sheet changed on both sides is left to the person to decide.
//!
//! What counts as changed: a sheet of the EWF project whose page file changed since the last sync (all of them when
//! the main file changed), and a sheet of the twin whose file differs from what it was at the last sync. Only a sheet
//! that reads differently in the two stores is a change at all.

use super::twin::{hash_files, hash_twin, open_session, twin_options, EwfLink};
use super::wide::{take_changes, WidePrints};
use kxewf::session::SymbolLookupFn;
use kxkxp::store::Project;
use kxmodel::edit::Book;
use kxmodel::SheetId;
use kxsdk::api::sync::{differences, fingerprints, rematch, sync, DifferenceKind, IdMap, Report, Scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What happened to a sheet in the EWF project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetChange {
    Changed,
    Added,
    Deleted,
}

/// A sheet taken over from the EWF project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Taken {
    pub number: i64,
    pub change: SheetChange,
}

/// A sheet changed on both sides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Conflict {
    pub number: i64,
    pub title: String,
    /// the sheet in the twin; none when the twin deleted it
    pub sheet: Option<SheetId>,
    /// what the EWF project did to it
    pub ewf: SheetChange,
}

/// Which side wins a conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// the sheet as the EWF project has it
    Ewf,
    /// the sheet as the twin has it; it goes into the EWF project with the next save
    Kloxy,
}

/// The result of reading the EWF project again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Reread {
    /// sheets changed only in the EWF project, now in the twin
    pub taken: Vec<Taken>,
    /// sheets changed only in the twin: they stay and go into the EWF project with the next save
    pub kept: Vec<i64>,
    /// sheets changed on both sides, waiting for a [`Choice`]
    pub conflicts: Vec<Conflict>,
    /// the logo or the attributes of the project, changed only in the EWF project and now in the twin
    pub project_taken: Vec<String>,
    /// what the twin could not take over, one German line each
    pub left: Vec<String>,
}

/// The sheets of a store by number.
fn sheets_of<X: Book>(x: &mut X) -> BTreeMap<i64, SheetId> {
    x.sheets().iter().filter_map(|i| x.open_sheet(i.number).map(|id| (i.number, id))).collect()
}

/// One German line per thing a sync could not do.
fn lines(report: &Report) -> Vec<String> {
    let mut out: Vec<String> = report.remaining.iter().map(|d| d.to_string()).collect();
    out.extend(report.refused.iter().map(|r| format!("{}: {}", r.edit, r.error)));
    out
}

/// Makes the sheets of `scope` in the twin like those of the EWF project; returns what could not be done.
fn take(project: &mut Project, s: &mut kxewf::session::Session, map: IdMap, scope: Scope) -> (IdMap, Vec<String>) {
    if scope.take.is_empty() && scope.drop.is_empty() {
        return (map, Vec::new());
    }
    let options = twin_options(project, None).with_scope(scope);
    let (back, report) = sync(s, project, map.flipped(), &options);
    (back.flipped(), lines(&report))
}

/// Reads the EWF project of the twin again. Sheets changed only in the EWF project are taken into `project`; the link
/// follows them. When nothing is left to decide the link is brought up to the EWF files, so the twin can be written
/// back; with conflicts it stays as it is until [`resolve`] has settled the last one. The twin is changed in memory
/// only: it is written with the next save, together with the link.
pub fn reread(project: &mut Project, link: &mut EwfLink, lookup: Option<SymbolLookupFn>) -> Result<Reread, String> {
    let kxs = project.folder.dir().to_path_buf();
    let ewf = link.ewf_of(&kxs);
    let now = hash_files(&ewf)?;
    let twin_now = hash_twin(&kxs);
    let mut s = open_session(&ewf, lookup)?;
    let map = rematch(project, &mut s, &link.ids);
    let diffs = differences(project, &mut s, &map);
    let differs = |n: i64| diffs.iter().any(|d| d.sheet == Some(n) && !matches!(d.kind, DifferenceKind::Attribute | DifferenceKind::SheetMissing | DifferenceKind::SheetExtra));
    let prints = fingerprints(&mut s);
    let main_changed = link.hashes.get("main.ewm") != now.get("main.ewm");
    // a sheet of the EWF project changed when it reads differently than at the last sync; a link without prints goes by the files
    let ewf_changed = |n: i64| match link.ewf_prints.get(&n) {
        Some(was) => prints.get(&n) != Some(was),
        None => {
            let name = kxewf::project::page_file_name(n);
            main_changed || link.hashes.get(&name) != now.get(&name)
        }
    };
    let file = kxkxp::io::sheet_file;
    // a link of the first version knows nothing of the twin: everything counts as changed there
    let twin_changed = |n: i64| link.twin_hashes.is_empty() || link.twin_hashes.get(&file(n)) != twin_now.get(&file(n));
    let (ewf_sheets, twin_sheets) = (sheets_of(&mut s), sheets_of(project));
    let title = |project: &mut Project, id: SheetId| project.head(id).map(|h| h.title).unwrap_or_default();

    let mut out = Reread::default();
    let mut scope = Scope::default();
    let numbers: std::collections::BTreeSet<i64> = ewf_sheets.keys().chain(twin_sheets.keys()).copied().collect();
    for n in numbers {
        let had = link.twin_hashes.contains_key(&file(n));
        match (ewf_sheets.get(&n).copied(), twin_sheets.get(&n).copied()) {
            (Some(e), Some(t)) => {
                let linked = link.ids.sheet(t).is_some();
                if linked && !differs(n) {
                    continue;
                }
                let (ours, theirs) = (!linked || twin_changed(n), ewf_changed(n));
                match (ours, theirs) {
                    (true, true) => out.conflicts.push(Conflict { number: n, title: title(project, t), sheet: Some(t), ewf: SheetChange::Changed }),
                    (true, false) => out.kept.push(n),
                    (false, true) => {
                        scope.take.push(e);
                        out.taken.push(Taken { number: n, change: SheetChange::Changed });
                    }
                    (false, false) => {}
                }
            }
            (Some(e), None) if had => {
                // the twin deleted the sheet
                if ewf_changed(n) {
                    out.conflicts.push(Conflict { number: n, title: ewf_title(&mut s, e), sheet: None, ewf: SheetChange::Changed });
                } else {
                    out.kept.push(n);
                }
            }
            (Some(e), None) => {
                scope.take.push(e);
                out.taken.push(Taken { number: n, change: SheetChange::Added });
            }
            (None, Some(t)) => {
                // only the twin has it: new there, or deleted in the EWF project
                if link.ids.sheet(t).is_none() {
                    out.kept.push(n);
                } else if twin_changed(n) {
                    out.conflicts.push(Conflict { number: n, title: title(project, t), sheet: Some(t), ewf: SheetChange::Deleted });
                } else {
                    scope.drop.push(t);
                    out.taken.push(Taken { number: n, change: SheetChange::Deleted });
                }
            }
            (None, None) => {}
        }
    }
    let (ids, left) = take(project, &mut s, map, scope);
    link.ids = ids;
    out.left = left;
    let wide = take_changes(project, &mut s, &link.wide, &link.ids);
    out.project_taken = wide.taken;
    out.left.extend(wide.left);
    if out.conflicts.is_empty() {
        link.hashes = now;
        link.ewf_prints = prints;
        link.wide = WidePrints::of(project);
    }
    Ok(out)
}

fn ewf_title(s: &mut kxewf::session::Session, id: SheetId) -> String {
    s.head(id).map(|h| h.title).unwrap_or_default()
}

/// Settles the conflict of sheet `number`: with [`Choice::Ewf`] the sheet is made like the EWF project has it (deleted
/// when the EWF project deleted it), with [`Choice::Kloxy`] it stays. The conflict leaves `pending`; with the last one
/// the link is brought up to the EWF files. Returns what could not be taken over.
pub fn resolve(project: &mut Project, link: &mut EwfLink, pending: &mut Vec<Conflict>, number: i64, choice: Choice, lookup: Option<SymbolLookupFn>) -> Result<Vec<String>, String> {
    let at = pending.iter().position(|c| c.number == number).ok_or_else(|| format!("Für Blatt {number} gibt es keinen offenen Konflikt."))?;
    let conflict = pending[at].clone();
    let ewf = link.ewf_of(project.folder.dir());
    let mut s = open_session(&ewf, lookup)?;
    let mut left = Vec::new();
    if choice == Choice::Ewf {
        let map = rematch(project, &mut s, &link.ids);
        let scope = match (conflict.ewf, conflict.sheet) {
            (SheetChange::Deleted, Some(t)) => Scope { take: vec![], drop: vec![t] },
            _ => Scope { take: sheets_of(&mut s).get(&number).copied().into_iter().collect(), drop: vec![] },
        };
        let (ids, lines) = take(project, &mut s, map, scope);
        link.ids = ids;
        left = lines;
    }
    pending.remove(at);
    if pending.is_empty() {
        link.ids = rematch(project, &mut s, &link.ids);
        link.hashes = hash_files(&ewf)?;
        link.ewf_prints = fingerprints(&mut s);
    }
    Ok(left)
}
