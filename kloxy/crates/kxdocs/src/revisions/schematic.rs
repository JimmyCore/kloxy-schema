//! What revisions write into the open schematic: title block rows, the change page, clouds and a prepared release. It
//! works through the operations of the model, so the same code serves an EWF project and a kloxy project.

use super::*;
use kxmodel::edit::{Edit, EditError, Figure, Fill, FormDef, Look, Looks, Rgb, Schematic, SheetEdit, Stroke};
use kxmodel::form::titleblock::plan_change_rows;
use kxmodel::{ElementId, ShapeKind, SheetId};
use std::sync::Arc;

type Form = Arc<FormDef>;

fn refused(e: EditError) -> String {
    e.to_string()
}

/// Writes the change rows ("Änderung / Datum / Visum") of every released revision (and `current`) into the title block
/// of each sheet they touch, when the settings ask for it. Returns the number of sheets written.
pub fn write_title_blocks<S: Schematic + ?Sized>(s: &mut S, st: &Store, current: Option<&Revision>) -> Result<usize, String> {
    if !st.settings.title_block {
        return Ok(0);
    }
    write_title_blocks_forced(s, st, current)
}

/// As [`write_title_blocks`], also when the settings do not ask for it.
pub fn write_title_blocks_forced<S: Schematic + ?Sized>(s: &mut S, st: &Store, current: Option<&Revision>) -> Result<usize, String> {
    let rows = title_rows(st, current);
    let mut n = 0;
    for (page, r) in rows {
        let Some(sheet) = s.open_sheet(page) else { continue };
        let Some(m) = s.sheet(sheet) else { continue };
        let (edits, shown) = plan_change_rows(&m, &r);
        for (text, to) in edits {
            s.apply(&Edit::SetText { sheet, text, to }).map_err(|e| format!("Schriftfeld Blatt {page}: {e}"))?;
        }
        if shown > 0 {
            n += 1;
        }
    }
    Ok(n)
}

/// The text of a sheet head set to `title` (the sheet's number, plant and place stay).
fn set_title<S: Schematic + ?Sized>(s: &mut S, sheet: SheetId, title: &str) -> Result<(), EditError> {
    let mut head = s.head(sheet).ok_or(EditError::NoSheet(sheet))?;
    head.title = title.to_string();
    s.apply_sheet(&SheetEdit::SetHead { sheet, head }).map(|_| ())
}

/// A thin line of the change sheet: a drawn line, not a wire.
fn thin() -> Stroke {
    Stroke { width: 0.5, ..Stroke::default() }
}

/// Creates (on `form`) or refreshes the change sheet `num`: a table of all revisions, newest first. Returns how many
/// revisions did not fit.
pub fn write_revision_sheet<S: Schematic + ?Sized>(s: &mut S, num: i64, title: &str, revs: &[SheetRevision], form: &Form) -> Result<usize, EditError> {
    let sheet = match s.open_sheet(num) {
        Some(id) => id,
        None => {
            s.apply_sheet(&SheetEdit::Add { number: num, title: title.to_string(), form: form.clone() })?.ok_or_else(|| EditError::Refused("Das Änderungsblatt liess sich nicht anlegen.".into()))?
        }
    };
    let m = s.sheet(sheet).ok_or(EditError::NoSheet(sheet))?;
    let stale: Vec<ElementId> = m.order.iter().copied().filter(|id| !m.form.contains(id)).collect();
    if !stale.is_empty() {
        s.apply(&Edit::Delete { sheet, ids: stale })?;
    }
    let h = &m.header;
    let (x0, x1) = (h.frame[0] + 30.0, h.frame[0] + h.frame[2] - 30.0);
    let top = h.frame[1] + h.frame[3];
    let y_min = h.frame[1] + 140.0;
    let cols = [x0, x0 + 55.0, x0 + 135.0, x0 + 235.0];
    let width = x1 - cols[3];
    let text = |s: &mut S, at: [f64; 2], t: &str, size: f64, italic: bool| -> Result<(), EditError> {
        let new = s.apply(&Edit::AddText { sheet, at, text: t.to_string(), size })?.new;
        if italic && !new.is_empty() {
            s.apply(&Edit::Restyle { sheet, ids: new, look: Look::Italic(true) })?;
        }
        Ok(())
    };
    let mut y = top - 70.0;
    for (x, t) in cols.iter().zip(["Index", "Datum", "Bearbeiter", "Änderung"]) {
        text(s, [*x, y], t, 11.0, true)?;
    }
    s.apply(&Edit::AddLine { sheet, from: [x0, y - 4.0], to: [x1, y - 4.0], stroke: thin() })?;
    y -= 22.0;
    let mut shown = 0;
    for r in revs {
        let mut lines: Vec<(f64, String, bool)> = wrap(&r.title, 10.0, width).into_iter().enumerate().map(|(k, d)| (10.0, d, k == 0)).collect();
        for l in &r.lines {
            for (k, w) in wrap(l, 9.0, width - 10.0).into_iter().enumerate() {
                lines.push((9.0, if k == 0 { format!("– {w}") } else { format!("  {w}") }, false));
            }
        }
        let need = lines.len() as f64 * 12.5 + 8.0;
        if y - need < y_min {
            break;
        }
        text(s, [cols[0], y], &r.index, 11.0, true)?;
        text(s, [cols[1], y], &r.date, 10.0, false)?;
        text(s, [cols[2], y], &r.author, 10.0, false)?;
        for (size, t, first) in lines {
            text(s, [cols[3], y], &t, size, first)?;
            y -= 12.5;
        }
        y -= 8.0;
        shown += 1;
    }
    let hidden = revs.len().saturating_sub(shown);
    if hidden > 0 {
        text(s, [cols[3], y_min - 12.0], &format!("… {hidden} ältere Revision{} im Revisionsverlauf von kloxy.ai", if hidden == 1 { "" } else { "en" }), 9.0, false)?;
    }
    set_title(s, sheet, title)?;
    Ok(hidden)
}

/// Lines of `text` no wider than `width` at `size`.
fn wrap(text: &str, size: f64, width: f64) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in text.split_whitespace() {
        let t = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if kxmodel::text_width(&t, size) > width && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
            cur = w.to_string();
        } else {
            cur = t;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Writes the change sheet from all released revisions (and `current`) on `form`; remembers its number in the
/// settings and returns it.
pub fn regen_sheet<S: Schematic + ?Sized>(s: &mut S, st: &mut Store, current: Option<Revision>, form: &Form) -> Result<i64, String> {
    let num = match st.settings.sheet_page {
        Some(n) => n,
        None => {
            let nums: Vec<i64> = s.sheets().iter().map(|x| x.number).collect();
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
    write_revision_sheet(s, num, &title, &list, form).map_err(|e| format!("Änderungsblatt konnte nicht erzeugt werden: {e}"))?;
    st.settings.sheet_page = Some(num);
    Ok(num)
}

/// The colour of the clouds, recognisable so that they can be found and removed again.
const CLOUD: Rgb = Rgb(0xD0, 0x30, 0x30);

/// Removes the clouds of a sheet (polygons in the cloud colour). Returns how many.
pub fn remove_clouds<S: Schematic + Looks + ?Sized>(s: &mut S, page: i64) -> Result<usize, EditError> {
    let Some(sheet) = s.open_sheet(page) else { return Ok(0) };
    let Some(m) = s.sheet(sheet) else { return Ok(0) };
    let looks = s.appearances(sheet);
    let ids: Vec<ElementId> = m.shapes.iter().filter(|x| x.kind == ShapeKind::Poly && looks.get(&x.id).and_then(|a| a.stroke.as_ref()).is_some_and(|k| k.color == CLOUD)).map(|x| x.id).collect();
    if !ids.is_empty() {
        s.apply(&Edit::Delete { sheet, ids: ids.clone() })?;
    }
    Ok(ids.len())
}

/// Draws a revision cloud around `rect` (x0, y0, x1, y1) into a sheet.
pub fn add_cloud<S: Schematic + ?Sized>(s: &mut S, page: i64, rect: [f64; 4]) -> Result<(), EditError> {
    let sheet = s.open_sheet(page).ok_or_else(|| EditError::Refused(format!("Blatt {page} gibt es nicht.")))?;
    let w = (rect[2] - rect[0]).abs().max((rect[3] - rect[1]).abs());
    let points = kxmodel::draw::shapes::cloud_pts(rect, (w / 14.0).clamp(7.0, 14.0));
    s.apply(&Edit::AddShape { sheet, figure: Figure::Polygon(points), stroke: Stroke { width: 1.2, color: CLOUD, dash: Vec::new() }, fill: Fill::None }).map(|_| ())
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
pub fn release_prepare<S: Schematic + Looks + ?Sized>(s: &mut S, st: &mut Store, i: usize, form: Option<&Form>) -> Result<Prepared, String> {
    let rev = st.revisions[i].clone();
    let used: Vec<&ChangeRec> = rev.changes.iter().filter(|c| !c.excluded).collect();
    let all: Vec<i64> = s.sheets().iter().map(|x| x.number).collect();
    let pages: Vec<i64> = if st.settings.index_changed_only { all.iter().copied().filter(|n| used.iter().any(|c| c.page == *n)).collect() } else { all.clone() };
    for n in &pages {
        let Some(sheet) = s.open_sheet(*n) else { continue };
        let Some(mut head) = s.head(sheet) else { continue };
        head.index = rev.index.clone();
        s.apply_sheet(&SheetEdit::SetHead { sheet, head }).map_err(refused)?;
    }
    if st.settings.sheet_enabled {
        let form = form.ok_or(NO_FORM)?;
        regen_sheet(s, st, Some(rev.clone()), form)?;
    }
    // clouds around the changes; those of the last revision go
    let mut clouds = 0;
    if st.settings.clouds {
        for n in &all {
            remove_clouds(s, *n).map_err(refused)?;
        }
        for c in used.iter().filter(|c| c.page > 0) {
            let Some(b) = c.new_box else { continue };
            if st.settings.sheet_page == Some(c.page) {
                continue;
            }
            if add_cloud(s, c.page, [b[0] - 5.0, b[1] - 5.0, b[2] + 5.0, b[3] + 5.0]).is_ok() {
                clouds += 1;
            }
        }
    }
    let mut cur = rev.clone();
    cur.date = kxmodel::form::today();
    let title_blocks = write_title_blocks(s, st, Some(&cur))?;
    Ok(Prepared { pages: pages.len(), title_blocks, clouds })
}

/// Answer when no form for the change sheet is found.
pub const NO_FORM: &str = "Kein Formular für das Änderungsblatt gefunden (Ordner „Formulare“ neben den Symbolen).";
