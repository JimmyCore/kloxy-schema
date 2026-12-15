//! The book: which sheets the two stores share, sheets added and deleted, heads.

use super::{IdMap, Run, SyncStore, Tally};
use kxmodel::edit::{EditError, HeadData, SheetEdit};
use kxmodel::SheetId;

/// A sheet of the source and the sheet of the target that is made like it.
pub(super) struct Pair {
    pub source: SheetId,
    pub target: SheetId,
}

/// The sheets of a store by number, each one read.
fn sheets_of<S: SyncStore>(s: &mut S) -> Vec<(i64, SheetId)> {
    let infos = s.sheets();
    infos.iter().filter_map(|i| s.open_sheet(i.number).map(|id| (i.number, id))).collect()
}

/// An index emptied is written as `-`, the index before the first revision, in some stores. `a` is what the store has,
/// `b` what it should have.
pub(super) fn same_head(a: &HeadData, b: &HeadData) -> bool {
    let index = |h: &HeadData| if h.index.trim() == "-" { String::new() } else { h.index.trim().to_string() };
    // a day the wanted head does not know is left as it is
    let created = b.created.is_empty() || a.created == b.created;
    a.title.trim() == b.title.trim() && a.plant.trim() == b.plant.trim() && a.place.trim() == b.place.trim() && index(a) == index(b) && created
}

/// Pairs the sheets of the stores, deletes the sheets of the target the source does not have, adds those it lacks and
/// sets the heads. A sheet without a pair in the map is paired with the sheet of the same number when there is one.
pub(super) fn sync_book<S: SyncStore, T: SyncStore>(source: &mut S, run: &mut Run<T>, map: &mut IdMap) -> Vec<Pair> {
    let src = sheets_of(source);
    let tgt = sheets_of(run.t);
    map.sheets.retain(|l| src.iter().any(|(_, s)| *s == l.source) && tgt.iter().any(|(_, t)| *t == l.target));
    let taken: Vec<(i64, SheetId)> = src.iter().filter(|(_, s)| run.o.takes(*s)).copied().collect();
    // a sheet nobody knows the pair of is the sheet of its number
    for (number, s) in &taken {
        if map.target_of(*s).is_some() {
            continue;
        }
        if let Some((_, t)) = tgt.iter().find(|(n, t)| n == number && map.source_of(*t).is_none()) {
            map.sheet_mut(*s, *t);
        }
    }
    // sheets of the target the source lacks go first: their numbers become free
    let gone: Vec<SheetId> = tgt.iter().filter(|(_, t)| map.source_of(*t).is_none() && run.o.drops(*t)).map(|(_, t)| *t).collect();
    for t in gone {
        run.apply_sheet(Tally::SheetDelete, SheetEdit::Delete { sheet: t });
    }
    let mut pairs = Vec::new();
    for (number, s) in &taken {
        let head = source.head(*s).unwrap_or_default();
        let target = match map.target_of(*s) {
            Some(t) => t,
            None => {
                // the sheet is made on the form it was drawn on, else on the one the options name
                let Some(form) = source.form_definition(*s).or_else(|| run.o.form.clone()) else {
                    run.r.refused.push(super::Refusal { sheet: None, edit: format!("neues Blatt {number}"), error: EditError::Refused("Für ein neues Blatt fehlt das Formular.".into()) });
                    continue;
                };
                let edit = SheetEdit::Add { number: *number, title: head.title.clone(), form };
                let Some(Some(t)) = run.apply_sheet(Tally::SheetAdd, edit) else { continue };
                map.sheet_mut(*s, t);
                t
            }
        };
        set_head(run, target, &head);
        pairs.push(Pair { source: *s, target });
    }
    pairs
}

/// Sets plant, place, title and index of a sheet of the target where they differ.
fn set_head<T: SyncStore>(run: &mut Run<T>, sheet: SheetId, want: &HeadData) {
    let Some(have) = run.t.head(sheet) else { return };
    if same_head(&have, want) {
        return;
    }
    // devices take plant and place of their sheet
    if have.plant.trim() != want.plant.trim() || have.place.trim() != want.place.trim() {
        run.apply_sheet(Tally::Head, SheetEdit::SetPlace { sheets: vec![sheet], plant: Some(want.plant.clone()), place: Some(want.place.clone()) });
    }
    let now = run.t.head(sheet).unwrap_or(have);
    if !same_head(&now, want) {
        run.apply_sheet(Tally::Head, SheetEdit::SetHead { sheet, head: want.clone() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(index: &str) -> HeadData {
        HeadData { title: "Einspeisung".into(), plant: "L01".into(), place: "TZ01".into(), index: index.into(), created: String::new() }
    }

    #[test]
    fn an_empty_index_and_the_dash_before_the_first_revision_are_the_same() {
        assert!(same_head(&head(""), &head("-")));
        assert!(same_head(&head("a"), &head(" a ")));
        assert!(!same_head(&head("a"), &head("b")));
        assert!(!same_head(&head(""), &HeadData { title: "Anderes".into(), ..head("") }));
    }
}
