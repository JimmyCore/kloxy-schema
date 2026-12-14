//! The register: tags of devices and cables, the numbered texts of their placements, and which placement is a view of which
//! device.

use super::{IdMap, Run, SyncStore, Tally};
use kxmodel::edit::Edit;
use kxmodel::{norm_tag, Class, ElementId, PlacementId, Role, SheetId, TagId};
use std::collections::{HashMap, HashSet};

/// The sheets (by number) the register is synced for; `None`: all.
type Pages<'a> = Option<&'a HashSet<i64>>;

fn wanted(pages: Pages, page: i64) -> bool {
    pages.is_none_or(|p| p.contains(&page))
}

/// The sheet of the target and the first element of the device that is placement `placement` there.
fn place_of<T: SyncStore>(run: &mut Run<T>, placement: PlacementId, sheets: &mut HashMap<i64, Option<SheetId>>) -> Option<(SheetId, ElementId)> {
    let info = run.t.devices().placement(placement)?.clone();
    let sheet = (*sheets.entry(info.page).or_insert_with(|| run.t.open_sheet(info.page)))?;
    let first = run.t.sheet(sheet)?.devices.iter().find(|d| d.placement == Some(placement))?.id;
    Some((sheet, first))
}

/// Splits the strips of the target the source has split: a main terminal of the source that is a further terminal in the
/// target, or one that shares its device there with a main terminal the source keeps apart, becomes a strip of its own
/// with the terminals that follow it. This comes before the renaming, which would give the whole strip the new tag.
pub(super) fn sync_splits<S: SyncStore, T: SyncStore>(source: &mut S, run: &mut Run<T>, map: &IdMap, pages: Pages) {
    let src = source.devices();
    let mut sheets = HashMap::new();
    // the device of the source each device of the target has been seen as
    let mut seen: HashMap<TagId, TagId> = HashMap::new();
    for sp in src.placements().iter().filter(|p| wanted(pages, p.page) && p.class == Class::Terminal && p.role == Role::Main) {
        let Some(tp) = map.placements.to_target(sp.id) else { continue };
        let (Some(want), Some(from)) = (src.tagged_of(sp.id), run.t.devices().tagged_of(tp).map(|t| t.id())) else { continue };
        let Some(info) = run.t.devices().placement(tp).cloned() else { continue };
        let apart = match info.role {
            Role::Part => true,
            Role::Main => seen.insert(from, want.id()).is_some_and(|first| first != want.id()),
            _ => false,
        };
        if !apart || want.tag().trim().is_empty() {
            continue;
        }
        // what follows it: the terminals the source holds under this one that the target still holds under another
        let rest: Vec<PlacementId> = src
            .placements()
            .iter()
            .filter(|q| q.id != sp.id && q.master == Some(sp.id))
            .filter_map(|q| map.placements.to_target(q.id))
            .filter(|t| run.t.devices().placement(*t).is_some_and(|i| i.master != Some(tp)))
            .collect();
        let tag = format!("-{}", want.tag().trim_start_matches('-'));
        let Some((sheet, terminal)) = place_of(run, tp, &mut sheets) else { continue };
        let rest: Vec<ElementId> = rest.into_iter().filter_map(|r| place_of(run, r, &mut sheets).filter(|(s, _)| *s == sheet).map(|(_, e)| e)).collect();
        run.apply(Tally::Link, Edit::SplitStrip { sheet, terminal, rest, tag });
    }
}

/// Renames the devices and cables of the target whose tag the source has changed: each stays what it is and every view
/// of it shows the new tag.
pub(super) fn rename_devices<S: SyncStore, T: SyncStore>(source: &mut S, run: &mut Run<T>, map: &IdMap, pages: Pages) {
    let src = source.devices();
    let mut sheets = HashMap::new();
    // renamed already, by the first placement of each device or cable of the target
    let mut done: HashSet<PlacementId> = HashSet::new();
    for sp in src.placements().iter().filter(|p| wanted(pages, p.page)) {
        let Some(tp) = map.placements.to_target(sp.id) else { continue };
        let now = run.t.devices();
        let (Some(want), Some(have)) = (src.tagged_of(sp.id).map(|d| d.tag().to_string()), now.tagged_of(tp)) else { continue };
        let first = have.placements().first().copied().unwrap_or(tp);
        if norm_tag(&want) == norm_tag(have.tag()) || want.trim().is_empty() || !done.insert(first) {
            continue;
        }
        let Some((sheet, device)) = place_of(run, tp, &mut sheets) else { continue };
        run.apply(Tally::Text, Edit::RenameDevice { sheet, device, tag: format!("-{}", want.trim_start_matches('-')) });
    }
}

/// Makes the views of the target views of what the source's are views of; a view takes its texts from the main symbol it
/// is joined to, so this comes before [`sync_numbered_texts`].
pub(super) fn sync_links<S: SyncStore, T: SyncStore>(source: &mut S, run: &mut Run<T>, map: &IdMap, pages: Pages) {
    let src = source.devices();
    let mut sheets = HashMap::new();
    for sp in src.placements().iter().filter(|p| wanted(pages, p.page)) {
        // a principle symbol is linked by its own operation
        if source.is_principle(sp.page) {
            continue;
        }
        let Some(tp) = map.placements.to_target(sp.id) else { continue };
        let Some(master) = sp.master.filter(|m| *m != sp.id).and_then(|m| map.placements.to_target(m)) else { continue };
        let now = run.t.devices();
        if now.placement(tp).and_then(|p| p.master) == Some(master) {
            continue;
        }
        let Some(to) = now.tagged_of(master).map(|t| t.id()) else { continue };
        let Some((sheet, view)) = place_of(run, tp, &mut sheets) else { continue };
        run.apply(Tally::Link, Edit::Link { sheet, view, to });
    }
}

/// Links the principle symbols of the target to the devices the source's are linked to and takes the link away from those
/// the source has unlinked; gives every symbol the fields (tag, location, article, texts 1 to 3) the source's show.
pub(super) fn sync_principle<S: SyncStore, T: SyncStore>(source: &mut S, run: &mut Run<T>, map: &mut IdMap, pages: Pages) {
    use kxmodel::edit::NewField;
    use kxmodel::Field;
    let src = source.devices();
    let mut sheets = HashMap::new();
    let principle: HashSet<i64> = src.placements().iter().map(|p| p.page).filter(|n| source.is_principle(*n)).collect();
    for sp in src.placements().iter().filter(|p| wanted(pages, p.page)) {
        let Some(tp) = map.placements.to_target(sp.id) else { continue };
        let Some((sheet, view)) = place_of(run, tp, &mut sheets) else { continue };
        let want = sp.master.filter(|m| *m != sp.id).and_then(|m| map.placements.to_target(m));
        let on_principle = principle.contains(&sp.page);
        if on_principle {
            let have = run.t.devices().placement(tp).and_then(|p| p.master).filter(|m| *m != tp);
            match (want, have) {
                (Some(master), have) if have != Some(master) => {
                    run.apply(Tally::Link, Edit::LinkPrinciple { sheet, view, master });
                }
                (None, Some(_)) if sp.master.is_none() => {
                    run.apply(Tally::Link, Edit::UnlinkPrinciple { sheet, view });
                    continue;
                }
                _ => {}
            }
            if want.is_none() {
                continue;
            }
        }
        let Some(src_sheet) = source.open_sheet(sp.page) else { continue };
        let Some(mine) = source.sheet(src_sheet) else { continue };
        let Some(theirs) = run.t.sheet(sheet) else { continue };
        let Some(now) = theirs.devices.iter().find(|d| d.id == view) else { continue };
        let Some(shown) = mine.devices.iter().find(|d| d.placement == Some(sp.id)) else { continue };
        let fields: Vec<NewField> = shown
            .texts
            .iter()
            .filter(|t| matches!(t.field, Field::Tag | Field::Location | Field::Type | Field::Text(1..=3)) && !now.texts.iter().any(|x| x.field == t.field))
            .filter_map(|t| t.at.map(|at| NewField { field: t.field.clone(), at, size: t.size }))
            .collect();
        if fields.is_empty() || run.apply(Tally::Text, Edit::AddFields { sheet, view, fields }).is_none() {
            continue;
        }
        // the new texts are the ones of the source
        let Some(now) = run.t.sheet(sheet).and_then(|m| m.devices.iter().find(|d| d.id == view).cloned()) else { continue };
        let link = map.sheet_mut(src_sheet, sheet);
        let mut seen: HashMap<Field, usize> = HashMap::new();
        for st in &shown.texts {
            let k = seen.entry(st.field.clone()).or_default();
            if let Some(tt) = now.texts.iter().filter(|t| t.field == st.field).nth(*k) {
                link.elements.insert(st.id, tt.id);
            }
            *k += 1;
        }
    }
}

/// Sets the numbered texts the register keeps of the placements, an emptied one included.
pub(super) fn sync_numbered_texts<S: SyncStore, T: SyncStore>(source: &mut S, run: &mut Run<T>, map: &IdMap, pages: Pages) {
    let src = source.devices();
    let mut sheets = HashMap::new();
    for sp in src.placements().iter().filter(|p| wanted(pages, p.page)) {
        let Some(tp) = map.placements.to_target(sp.id) else { continue };
        let Some(have) = run.t.devices().placement(tp).cloned() else { continue };
        let mut numbers: Vec<u8> = sp.texts.iter().chain(&have.texts).map(|t| t.0).collect::<HashSet<u8>>().into_iter().collect();
        numbers.sort_unstable();
        for n in numbers {
            if sp.text(n).trim() == have.text(n).trim() {
                continue;
            }
            let Some((sheet, device)) = place_of(run, tp, &mut sheets) else { break };
            run.apply(Tally::Text, Edit::SetNumberedText { sheet, device, number: n, text: sp.text(n).to_string() });
        }
    }
}
