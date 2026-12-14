//! Revisions on the sheet: colour marks of the changes, side-by-side comparison with an earlier index, the question
//! when a released schema is opened, and the parts of the revision PDF (clouds with the index on the changed sheets,
//! the change list). The revisions themselves are `crate::revisions`, the comparisons `kxewf::revision`.
//!
//! Nothing here changes the schema.

use crate::revisions::{kloxy, merged_changes, open_index, rec_of, ChangeRec, OpenKloxy, Revision, RevisionFolder, Store, NOT_A_PROJECT};
use kxewf::doc::PageHeader;
use kxewf::draw::{doc_items, Color, Item, Prim};
use kxewf::pdf::PdfPage;
use kxewf::project::Project;
use kxewf::raw::Record;
use kxewf::revision::{diff_docs, extract_snapshot, ChangeKind};
use kxewf::session::Session;
use kxkxp::store::Project as KloxyProject;
use kxmodel::edit::Store as _;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;

/// A change with its place on the sheet (frame x0, y0, x1, y1 in the new and in the old state).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RevMark {
    pub page: i64,
    /// "neu", "geändert", "verschoben", "entfallen", "Blatt neu", "Blatt entfallen"
    pub kind: String,
    pub what: String,
    pub new_box: Option<[f64; 4]>,
    pub old_box: Option<[f64; 4]>,
    pub manual: bool,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct RevMarks {
    pub gen: u64,
    /// revision whose changes the marks show ("" = none)
    pub id: String,
    pub index: String,
    /// the revision is still open: the changes are computed fresh against the last released state
    pub open: bool,
    pub marks: Vec<RevMark>,
    /// why there is nothing to show
    pub message: String,
}

impl RevMarks {
    /// Nothing to show, and why.
    pub fn none(gen: u64, message: impl Into<String>) -> Self {
        RevMarks { gen, message: message.into(), ..Default::default() }
    }
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct RevCompare {
    pub id: String,
    pub index: String,
    pub date: String,
    /// changes of this sheet between the old state and today
    pub changes: Vec<RevMark>,
    /// the sheet existed in the old state
    pub existed: bool,
}

/// Question when a released schema is opened.
#[derive(Serialize, Clone, Debug, Default)]
pub struct RevOpenAsk {
    pub ask: bool,
    pub last_index: String,
    pub last_date: String,
    pub next_index: String,
    /// changes since the released state (the schema was edited after the release)
    pub differs: usize,
}

fn mark_of(c: &ChangeRec) -> RevMark {
    RevMark { page: c.page, kind: c.kind.clone(), what: c.what.clone(), new_box: c.new_box, old_box: c.old_box, manual: c.manual }
}

fn kind_of(label: &str) -> ChangeKind {
    [ChangeKind::New, ChangeKind::Changed, ChangeKind::Moved, ChangeKind::Removed, ChangeKind::PageNew, ChangeKind::PageRemoved].into_iter().find(|k| k.label() == label).unwrap_or(ChangeKind::Changed)
}

/// Colour of a kind of change (clouds in the PDF).
fn kind_rgb(k: ChangeKind) -> Color {
    match k {
        ChangeKind::New | ChangeKind::PageNew => Color(0, 160, 70),
        ChangeKind::Changed => Color(235, 130, 0),
        ChangeKind::Moved => Color(30, 110, 230),
        ChangeKind::Removed | ChangeKind::PageRemoved => Color(214, 48, 49),
    }
}

/// Revision `id` (or the open one, otherwise the last released) and its place in the store.
pub fn pick(st: &Store, id: Option<&str>) -> Option<usize> {
    match id {
        Some(id) => st.revisions.iter().position(|r| r.id == id),
        None => open_index(st).or_else(|| st.revisions.iter().rposition(|r| r.frozen)),
    }
}

/// An old state (snapshot of a released revision), unpacked into the temp folder; removed on drop.
struct OldState {
    id: String,
    dir: PathBuf,
    project: Project,
    logos: Vec<Record>,
    /// sheets of the old state, read once (the comparison runs again after every change)
    docs: HashMap<i64, kxewf::doc::Doc>,
}

impl Drop for OldState {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl OldState {
    fn load(folder: &RevisionFolder, id: &str) -> Result<OldState, String> {
        let st = folder.store()?;
        if !st.revisions.iter().any(|r| r.id == id && r.frozen) {
            return Err(format!("Revision „{id}“ ist nicht freigegeben: es gibt keinen gesicherten Stand."));
        }
        // own folder: `RevisionFolder::old_project` removes its folder after use
        let rdir = folder.dir();
        let key = rdir.to_string_lossy().bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
        let dir = std::env::temp_dir().join(format!("kloxy-revview-{key:x}-{id}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        extract_snapshot(&rdir.join("snapshots").join(id), &dir).map_err(|e| format!("Stand {id} nicht lesbar: {e}"))?;
        let project = match Project::open(&dir) {
            Ok(p) => p,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(format!("Stand {id} nicht lesbar: {e}"));
            }
        };
        let logos: Vec<Record> = project.main.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
        Ok(OldState { id: id.to_string(), dir, project, logos, docs: HashMap::new() })
    }
}

/// An old state of a kloxy schematic (snapshot of a released revision), unpacked into the temp folder and opened;
/// removed on drop.
struct OldKloxy {
    id: String,
    dir: PathBuf,
    project: KloxyProject,
}

impl Drop for OldKloxy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The revision view of one open schema: the colour marks per state and the unpacked old state, kept between calls.
#[derive(Default)]
pub struct RevView {
    marks: Option<(u64, String, RevMarks)>,
    old: Option<OldState>,
    old_kloxy: Option<OldKloxy>,
}

impl RevView {
    /// The unpacked old state and the marks are stale (a state was replaced): load them again next time.
    pub fn forget(&mut self) {
        self.old = None;
        self.old_kloxy = None;
        self.marks = None;
    }

    /// The state of the released revision `id` of a kloxy schematic, unpacked once until another one is chosen.
    fn old_kloxy(&mut self, folder: &RevisionFolder, id: &str, open: OpenKloxy) -> Result<&OldKloxy, String> {
        if self.old_kloxy.as_ref().map(|o| o.id != id).unwrap_or(true) {
            self.old_kloxy = None;
            let (project, dir) = folder.old_kloxy(id, open)?;
            self.old_kloxy = Some(OldKloxy { id: id.to_string(), dir, project });
        }
        Ok(self.old_kloxy.as_ref().expect("old state loaded above"))
    }

    /// The state of the released revision `id`, unpacked once until another one is chosen.
    fn old(&mut self, folder: &RevisionFolder, id: &str) -> Result<&mut OldState, String> {
        if self.old.as_ref().map(|o| o.id != id).unwrap_or(true) {
            self.old = None;
            self.old = Some(OldState::load(folder, id)?);
        }
        Ok(self.old.as_mut().expect("old state loaded above"))
    }

    /// Colour marks of the changes. Without `id` those of the open revision, computed fresh against the last released
    /// state (manual entries and exclusions stay); with `id` the stored entries of that revision. Kept per state of the
    /// schema (`gen`) and of `revisions.json`. When there is nothing to show, `message` says why.
    pub fn marks(&mut self, s: &mut Session, folder: Option<&RevisionFolder>, id: Option<&str>, gen: u64) -> RevMarks {
        self.marks_with(folder, id, gen, |view, folder, st, i| view.fresh_changes(s, folder, st, i))
    }

    /// [`RevView::marks`] of a kloxy schematic `k` (`open` opens the old state).
    pub fn marks_kloxy(&mut self, k: &KloxyProject, open: OpenKloxy, folder: Option<&RevisionFolder>, id: Option<&str>, gen: u64) -> RevMarks {
        self.marks_with(folder, id, gen, |view, folder, st, i| view.fresh_changes_kloxy(k, open, folder, st, i))
    }

    /// The marks, kept per state; `fresh` computes the changes of the open revision `i` against the last released state.
    fn marks_with(&mut self, folder: Option<&RevisionFolder>, id: Option<&str>, gen: u64, fresh: impl FnOnce(&mut Self, &RevisionFolder, &Store, usize) -> Result<Vec<ChangeRec>, String>) -> RevMarks {
        let Some(folder) = folder else { return RevMarks::none(gen, NOT_A_PROJECT) };
        // the state of revisions.json belongs to the key: manual entries and new revisions do not change `gen`
        let stamp = std::fs::metadata(folder.dir().join("revisions.json")).ok().map(|m| format!("{}:{:?}", m.len(), m.modified().ok())).unwrap_or_default();
        let key = format!("{}|{}", id.unwrap_or(""), stamp);
        if let Some((g, k, m)) = &self.marks {
            if *g == gen && *k == key {
                return m.clone();
            }
        }
        let m = self.marks_now(folder, id, gen, fresh);
        self.marks = Some((gen, key, m.clone()));
        m
    }

    fn marks_now(&mut self, folder: &RevisionFolder, id: Option<&str>, gen: u64, fresh: impl FnOnce(&mut Self, &RevisionFolder, &Store, usize) -> Result<Vec<ChangeRec>, String>) -> RevMarks {
        let st = match folder.read() {
            Ok(Some(st)) => st,
            Ok(None) => return RevMarks::none(gen, "Die Revisionsverwaltung läuft noch nicht."),
            Err(e) => return RevMarks::none(gen, e),
        };
        let Some(i) = pick(&st, id) else { return RevMarks::none(gen, "Keine Revision vorhanden.") };
        let open = !st.revisions[i].frozen && id.is_none();
        let changes: Vec<ChangeRec> = if open {
            // compute fresh against the remembered old state, but do not write the file: only looking
            match fresh(self, folder, &st, i) {
                Ok(c) => c,
                Err(e) => return RevMarks::none(gen, e),
            }
        } else {
            st.revisions[i].changes.clone()
        };
        let r = &st.revisions[i];
        let marks: Vec<RevMark> = changes.iter().filter(|c| !c.excluded).map(mark_of).collect();
        let message = if marks.is_empty() { format!("Index {}: keine Änderungen erfasst.", r.index) } else { String::new() };
        RevMarks { gen, id: r.id.clone(), index: r.index.clone(), open, marks, message }
    }

    /// Changes of the open revision `i` fresh against the last released state; manual entries, exclusions and
    /// reworded texts of the stored list stay (like `RevisionFolder::refresh_in`, without writing).
    fn fresh_changes(&mut self, s: &mut Session, folder: &RevisionFolder, st: &Store, i: usize) -> Result<Vec<ChangeRec>, String> {
        let base = st.revisions[..i].iter().rev().find(|r| r.frozen).map(|r| r.id.clone()).ok_or("Kein freigegebener Stand zum Vergleichen.")?;
        let skip: Vec<i64> = st.settings.sheet_page.into_iter().collect();
        let old = self.old(folder, &base)?;
        let fresh = s.diff_against_cached(&old.project, &skip, &mut old.docs).map_err(|e| format!("Vergleich fehlgeschlagen: {e}"))?;
        Ok(merged_changes(&st.revisions[i].changes, fresh.iter().map(rec_of).collect()))
    }

    /// [`RevView::fresh_changes`] for a kloxy schematic.
    fn fresh_changes_kloxy(&mut self, new: &KloxyProject, open: OpenKloxy, folder: &RevisionFolder, st: &Store, i: usize) -> Result<Vec<ChangeRec>, String> {
        let base = st.revisions[..i].iter().rev().find(|r| r.frozen).map(|r| r.id.clone()).ok_or("Kein freigegebener Stand zum Vergleichen.")?;
        let skip: Vec<i64> = st.settings.sheet_page.into_iter().collect();
        let old = self.old_kloxy(folder, &base, open)?;
        Ok(merged_changes(&st.revisions[i].changes, kloxy::changes(&old.project, new, &skip)))
    }

    /// Sheet `page` in the state of revision `id`: its header and draw items.
    pub fn old_page(&mut self, folder: &RevisionFolder, id: &str, page: i64) -> Result<(PageHeader, Vec<Item>), String> {
        let old = self.old(folder, id)?;
        if old.project.page_by_num(page).is_none() {
            return Err(format!("Das Blatt {page} gab es in diesem Stand noch nicht."));
        }
        let doc = old.project.load_page(page).map_err(|e| format!("Blatt {page}: {e}"))?;
        Ok((doc.header(), doc_items(&doc, &old.logos)))
    }

    /// Changes of sheet `page` between the state `id` and today.
    pub fn compare(&mut self, s: &mut Session, folder: &RevisionFolder, id: &str, page: i64) -> Result<RevCompare, String> {
        let (index, date) = {
            let st = folder.store()?;
            let r = st.revisions.iter().find(|r| r.id == id).ok_or_else(|| format!("Revision „{id}“ gibt es nicht."))?;
            (r.index.clone(), r.date.clone())
        };
        s.ensure_loaded(page).map_err(|e| format!("Blatt {page}: {e}"))?;
        let old = self.old(folder, id)?;
        let Some(new_doc) = s.doc(page) else { return Err(format!("Blatt {page} gibt es nicht.")) };
        if old.project.page_by_num(page).is_none() {
            return Ok(RevCompare { id: id.into(), index, date, changes: vec![], existed: false });
        }
        let old_doc = old.project.load_page(page).map_err(|e| format!("Blatt {page}: {e}"))?;
        let changes = diff_docs(&old_doc, &old.logos, new_doc, &s.logos(), page)
            .into_iter()
            .map(|c| RevMark { page: c.page, kind: c.kind.label().into(), what: c.what, new_box: c.new_box, old_box: c.old_box, manual: false })
            .collect();
        Ok(RevCompare { id: id.into(), index, date, changes, existed: true })
    }

    /// [`RevView::old_page`] of a kloxy schematic.
    pub fn old_page_kloxy(&mut self, folder: &RevisionFolder, id: &str, page: i64, open: OpenKloxy) -> Result<(PageHeader, Vec<Item>), String> {
        let old = &self.old_kloxy(folder, id, open)?.project;
        let sheet = old.sheet_numbered(page).ok_or_else(|| format!("Das Blatt {page} gab es in diesem Stand noch nicht."))?;
        let model = old.sheet(sheet).ok_or_else(|| format!("Blatt {page}: nicht lesbar."))?;
        let items = old.draw(sheet).ok_or_else(|| format!("Blatt {page}: nicht lesbar."))?;
        Ok((model.header.clone(), items))
    }

    /// [`RevView::compare`] of a kloxy schematic `new`.
    pub fn compare_kloxy(&mut self, new: &KloxyProject, open: OpenKloxy, folder: &RevisionFolder, id: &str, page: i64) -> Result<RevCompare, String> {
        let (index, date) = {
            let st = folder.store()?;
            let r = st.revisions.iter().find(|r| r.id == id).ok_or_else(|| format!("Revision „{id}“ gibt es nicht."))?;
            (r.index.clone(), r.date.clone())
        };
        let new_sheet = new.sheet_numbered(page).and_then(|s| new.sheet(s)).ok_or_else(|| format!("Blatt {page} gibt es nicht."))?;
        let old = &self.old_kloxy(folder, id, open)?.project;
        let Some(old_sheet) = old.sheet_numbered(page).and_then(|s| old.sheet(s)) else {
            return Ok(RevCompare { id: id.into(), index, date, changes: vec![], existed: false });
        };
        let changes = kloxy::sheet_changes(page, &old_sheet, &new_sheet).iter().map(mark_of).collect();
        Ok(RevCompare { id: id.into(), index, date, changes, existed: true })
    }
}

/// [`open_ask`] for a kloxy schematic `new`.
pub fn open_ask_kloxy(new: &KloxyProject, open: OpenKloxy, folder: &RevisionFolder) -> RevOpenAsk {
    let Ok(Some(st)) = folder.read() else { return RevOpenAsk::default() };
    if open_index(&st).is_some() {
        return RevOpenAsk::default();
    }
    let Some(last) = st.revisions.last().filter(|r| r.frozen) else { return RevOpenAsk::default() };
    let next_index = st.settings.scheme().next(&last.index);
    let skip: Vec<i64> = st.settings.sheet_page.into_iter().collect();
    let differs = match folder.old_kloxy(&last.id, open) {
        Ok((old, tmp)) => {
            let n = kloxy::changes(&old, new, &skip).len();
            let _ = std::fs::remove_dir_all(&tmp);
            n
        }
        Err(_) => 0,
    };
    RevOpenAsk { ask: true, last_index: last.index.clone(), last_date: last.date.clone(), next_index, differs }
}

/// When the schema is released (the last revision is released, none is open), the UI asks whether a new revision
/// begins. `differs` counts the changes since the release.
pub fn open_ask(s: &mut Session, folder: &RevisionFolder) -> RevOpenAsk {
    let Ok(Some(st)) = folder.read() else { return RevOpenAsk::default() };
    if open_index(&st).is_some() {
        return RevOpenAsk::default();
    }
    let Some(last) = st.revisions.last().filter(|r| r.frozen) else { return RevOpenAsk::default() };
    let next_index = st.settings.scheme().next(&last.index);
    let skip: Vec<i64> = st.settings.sheet_page.into_iter().collect();
    let differs = match folder.old_project(&last.id) {
        Ok((old, tmp)) => {
            let r = s.diff_against(&old, &skip);
            let _ = std::fs::remove_dir_all(&tmp);
            r.map(|v| v.len()).unwrap_or(0)
        }
        Err(_) => 0,
    };
    RevOpenAsk { ask: true, last_index: last.index.clone(), last_date: last.date.clone(), next_index, differs }
}

/// Sheets of a revision with changes (not excluded), in order.
pub fn changed_pages(rev: &Revision) -> Vec<i64> {
    let mut pages: Vec<i64> = rev.changes.iter().filter(|c| !c.excluded && c.page > 0).map(|c| c.page).collect();
    pages.sort();
    pages.dedup();
    pages
}

/// Marks the changes of `rev` on sheet `page`: each as a cloud in the colour of its kind with a triangle and the index.
pub fn annotate(items: &mut Vec<Item>, rev: &Revision, page: i64) {
    for c in rev.changes.iter().filter(|c| c.page == page && !c.excluded) {
        let Some(b) = c.new_box.or(c.old_box) else { continue };
        let col = kind_rgb(kind_of(&c.kind));
        let r = [b[0] - 5.0, b[1] - 5.0, b[2] + 5.0, b[3] + 5.0];
        let w = (r[2] - r[0]).abs().max((r[3] - r[1]).abs());
        items.push(Item {
            obj: None,
            prim: Prim::Path {
                pts: kxewf::cloud::cloud_pts(r, (w / 14.0).clamp(7.0, 14.0)),
                closed: true,
                stroke: Some(kxewf::draw::Stroke { width: 1.3, color: col, dash: if c.new_box.is_none() { vec![5.0, 3.0] } else { vec![] } }),
                fill: None,
            },
        });
        // triangle with the index at the upper right corner of the cloud
        let (tx, ty, ts) = (r[2] + 4.0, r[3] + 4.0, 16.0);
        items.push(Item {
            obj: None,
            prim: Prim::Path {
                pts: vec![[tx, ty], [tx + ts, ty], [tx + ts / 2.0, ty + ts * 0.87]],
                closed: true,
                stroke: Some(kxewf::draw::Stroke { width: 0.8, color: col, dash: vec![] }),
                fill: None,
            },
        });
        items.push(pdf_text(tx + ts / 2.0 - kxewf::draw::text_width(&rev.index, 8.0) / 2.0, ty + 1.5, 8.0, &rev.index, true));
    }
}

/// File name proposed for the revision PDF of `title` (a project file name) at `index`.
pub fn pdf_name(title: &str, index: Option<&str>) -> String {
    let t = title.trim_end_matches(".ewf").trim_end_matches(".ewd").trim_end_matches(".kxs");
    match index {
        Some(i) => format!("{t}_Index_{i}.pdf"),
        None => format!("{t}_Revision.pdf"),
    }
}

fn pdf_text(x: f64, y: f64, size: f64, text: &str, bold: bool) -> Item {
    Item {
        obj: None,
        prim: Prim::Text {
            origin: [x, y],
            w: kxewf::draw::text_width(text, size) + 2.0,
            h: size * 1.2,
            text: text.to_string(),
            size,
            just: 0,
            bold,
            italic: false,
            line: 1.0,
            rotate: 0.0,
            color: Color::BLACK,
            font: "Helvetica".into(),
            kern: 0.0,
        },
    }
}

/// Cuts a text so it fits the width.
fn fit_text(text: &str, size: f64, width: f64) -> String {
    if kxewf::draw::text_width(text, size) <= width {
        return text.to_string();
    }
    let mut s = String::new();
    for c in text.chars() {
        if kxewf::draw::text_width(&format!("{s}{c}…"), size) > width {
            break;
        }
        s.push(c);
    }
    format!("{s}…")
}

/// A4 pages with the list of changes of a revision, ordered by sheet.
pub fn change_list_pages(rev: &Revision, project: &str) -> Vec<PdfPage> {
    let (w, h) = (595.28, 841.89);
    let mut entries: Vec<&ChangeRec> = rev.changes.iter().filter(|c| !c.excluded).collect();
    entries.sort_by(|a, b| a.page.cmp(&b.page).then(a.what.cmp(&b.what)));
    let mut pages: Vec<PdfPage> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    let mut y = h - 70.0;
    let head = |items: &mut Vec<Item>, y: &mut f64, first: bool| {
        if first {
            items.push(pdf_text(50.0, h - 60.0, 18.0, "Änderungsliste", true));
            items.push(pdf_text(50.0, h - 82.0, 11.0, &format!("{project}, Index {}", rev.index), false));
            let sub = [rev.title.trim(), &rev.date, &rev.author].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ");
            items.push(pdf_text(50.0, h - 98.0, 10.0, &fit_text(&sub, 10.0, 490.0), false));
            *y = h - 128.0;
        } else {
            *y = h - 60.0;
        }
        items.push(pdf_text(50.0, *y, 10.0, "Blatt", true));
        items.push(pdf_text(100.0, *y, 10.0, "Änderung", true));
        *y -= 16.0;
    };
    head(&mut items, &mut y, true);
    if entries.is_empty() {
        items.push(pdf_text(50.0, y, 10.0, "Keine Änderungen erfasst.", false));
    }
    let mut last_page = i64::MIN;
    for c in entries {
        if y < 60.0 {
            pages.push(PdfPage { width: w, height: h, items: std::mem::take(&mut items) });
            head(&mut items, &mut y, false);
            last_page = i64::MIN;
        }
        if c.page != last_page {
            items.push(pdf_text(50.0, y, 10.0, &if c.page > 0 { c.page.to_string() } else { "–".into() }, false));
            last_page = c.page;
        }
        items.push(pdf_text(100.0, y, 10.0, &fit_text(&c.what, 10.0, 440.0), false));
        y -= 14.0;
    }
    pages.push(PdfPage { width: w, height: h, items });
    pages
}

/// The words of `text` broken into lines of at most `width` points.
fn wrap_text(text: &str, size: f64, width: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && kxewf::draw::text_width(&next, size) > width {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = next;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// A4 pages with the check record of a released revision: the result of its check run, the reason when a red gate was
/// passed, the steps and the findings. Empty when the revision carries no check.
pub fn check_record_pages(rev: &Revision, project: &str) -> Vec<PdfPage> {
    use kxmodel::pipeline::StepStatus;
    let Some(report) = &rev.check else { return Vec::new() };
    let (w, h) = (595.28, 841.89);
    let mut pages: Vec<PdfPage> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    let mut y = h - 60.0;
    items.push(pdf_text(50.0, y, 18.0, "Prüfbericht", true));
    y -= 22.0;
    items.push(pdf_text(50.0, y, 11.0, &format!("{project}, Index {}", rev.index), false));
    y -= 18.0;
    items.push(pdf_text(50.0, y, 10.0, &fit_text(&format!("Prüfablauf «{}»", report.pipeline), 10.0, 490.0), false));
    y -= 22.0;
    let result = match (report.red, &report.overridden) {
        (false, _) => "Ergebnis: grün",
        (true, Some(_)) => "Ergebnis: rot, trotzdem freigegeben",
        (true, None) => "Ergebnis: rot",
    };
    items.push(pdf_text(50.0, y, 13.0, result, true));
    y -= 18.0;
    if let Some(reason) = &report.overridden {
        items.push(pdf_text(50.0, y, 10.0, "Begründung:", true));
        y -= 14.0;
        for line in wrap_text(reason, 10.0, 490.0) {
            items.push(pdf_text(50.0, y, 10.0, &line, false));
            y -= 13.0;
        }
        y -= 4.0;
    }
    let c = &report.counts;
    items.push(pdf_text(50.0, y, 10.0, &format!("{} Fehler, {} Warnungen, {} Hinweise", c.error, c.warning, c.info), false));
    y -= 22.0;
    let mut lines: Vec<(bool, String)> = Vec::new();
    for step in &report.steps {
        let status = match step.status {
            StepStatus::Ran => format!("{} Fehler, {} Warnungen, {} Hinweise", step.counts.error, step.counts.warning, step.counts.info),
            StepStatus::Off => "ausgeschaltet".to_string(),
            StepStatus::NotRun => format!("lief nicht{}", if step.note.is_empty() { String::new() } else { format!(": {}", step.note) }),
        };
        lines.push((true, format!("{}: {status}", step.name)));
        for f in &step.found {
            let at = if f.page > 0 { format!("Blatt {}: ", f.page) } else { String::new() };
            lines.push((false, format!("{at}{}", f.text)));
        }
        if step.counts.total() as usize > step.found.len() {
            lines.push((false, format!("und {} weitere", step.counts.total() as usize - step.found.len())));
        }
    }
    for (bold, text) in lines {
        if y < 60.0 {
            pages.push(PdfPage { width: w, height: h, items: std::mem::take(&mut items) });
            y = h - 60.0;
        }
        let (x, size, width) = if bold { (50.0, 10.0, 490.0) } else { (64.0, 9.0, 476.0) };
        items.push(pdf_text(x, y, size, &fit_text(&text, size, width), bold));
        y -= if bold { 15.0 } else { 12.0 };
    }
    pages.push(PdfPage { width: w, height: h, items });
    pages
}
