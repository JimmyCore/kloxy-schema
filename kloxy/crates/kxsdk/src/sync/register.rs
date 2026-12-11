//! The register: tags of devices and cables, the numbered texts of their placements, and which placement is a view of which
//! device.

use super::{IdMap, Run, SyncStore, Tally};
use kxmodel::edit::Edit;
use kxmodel::{norm_tag, ElementId, PlacementId, SheetId};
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
