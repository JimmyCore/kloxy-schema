//! What revisions write into the open schematic: title block rows, the change page and a prepared release.

use super::*;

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

/// Writes the change sheet from all released revisions (and `current`) on `form`; remembers its number in the
/// settings and returns it.
pub fn regen_sheet(s: &mut Session, st: &mut Store, current: Option<Revision>, form: &Path) -> Result<i64, String> {
    let num = match st.settings.sheet_page {
        Some(n) => n,
        None => {
            let nums = s.page_nums();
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
    let all = s.page_nums();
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
