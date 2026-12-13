//! Pairing the elements of two stores again by what they are, for stores whose ids do not last. An EWF project keeps no
//! ids: its elements are numbered by their place in the file when it is read, so every id of the last reading is
//! wrong once something was inserted or deleted, by a save or by another program. Devices are paired through the
//! register and by symbol, tag and place; the rest by where it is and what it says, and what is left of a kind in
//! equal numbers on both sides is taken as the same thing changed.

use super::sheet::{pair_form, pair_members};
use super::{IdMap, Pairs, SheetLink, SyncStore};
use kxmodel::{ElementId, PlacementId, Sheet, P};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::hash::Hash;

/// The pairs of `source` and `target` made again: sheets of the same number that `hint` knows the source sheet of, then
/// their elements. What `hint` says about devices (placements of the register that last) is tried first, so devices
/// that moved stay the same device.
pub fn rematch<S: SyncStore, T: SyncStore>(source: &mut S, target: &mut T, hint: &IdMap) -> IdMap {
    let mut map = IdMap::default();
    for info in source.sheets() {
        let Some(sid) = source.open_sheet(info.number) else { continue };
        if hint.sheet(sid).is_none() {
            continue;
        }
        let Some(tid) = target.open_sheet(info.number) else { continue };
        let (Some(a), Some(b)) = (source.sheet(sid), target.sheet(tid)) else { continue };
        let mut link = SheetLink { source: sid, target: tid, elements: Pairs::default() };
        pair_sheet(&a, &b, &hint.placements, &mut link, &mut map.placements);
        map.sheets.push(link);
    }
    map
}

/// What every sheet of the store reads like, by sheet number: a short hash of its head and of what it shows (devices
/// with their tags, places, pins and texts, wires, junctions, texts and figures), without ids and to a tenth of a
/// point. Two stores or two states of one store that read alike have the same print, whatever their ids and bytes.
pub fn fingerprints<S: SyncStore>(store: &mut S) -> BTreeMap<i64, String> {
    let mut out = BTreeMap::new();
    for info in store.sheets() {
        let Some(id) = store.open_sheet(info.number) else { continue };
        let (Some(m), Some(head)) = (store.sheet(id), store.head(id)) else { continue };
        let mut lines: Vec<String> = Vec::new();
        // a lock is part of what a sheet reads like
        let lock = |id: ElementId| if m.user_locked.contains(&id) { "|locked" } else { "" };
        for d in &m.devices {
            let pins: Vec<String> = d.pins.iter().map(|p| format!("{}@{:?}", p.name, at(p.at))).collect();
            let texts: Vec<String> = d.texts.iter().map(|t| format!("{:?}={}", t.field, t.text)).collect();
            lines.push(format!("d|{}|{}|{:?}|{}|{pins:?}|{texts:?}{}", d.symbol_name, d.tag(), at(d.at), d.article.trim(), lock(d.id)));
        }
        lines.extend(m.wires.iter().map(|w| format!("w|{:?}{}", line(w.a, w.b), lock(w.id))));
        lines.extend(m.junctions.iter().map(|j| format!("j|{:?}{}", at(j.at), lock(j.id))));
        lines.extend(m.texts.iter().map(|t| format!("t|{}|{:?}{}", t.text, at(t.at), lock(t.id))));
        lines.extend(m.shapes.iter().map(|s| format!("s|{}{}", shape_key(s), lock(s.id))));
        lines.extend(m.loose_texts.iter().map(|t| format!("l|{}|{:?}{}", t.text, t.at.map(at), lock(t.id))));
        lines.sort();
        let index = if head.index.trim() == "-" { "" } else { head.index.trim() };
        lines.push(format!("h|{}|{}|{}|{index}", head.title.trim(), head.plant.trim(), head.place.trim()));
        let h = lines
            .join(
                "
",
            )
            .bytes()
            .fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        out.insert(info.number, format!("{h:016x}"));
    }
    out
}

/// Position rounded to a tenth of a point: what two stores that read alike agree on.
fn at(p: P) -> (i64, i64) {
    ((p[0] * 10.0).round() as i64, (p[1] * 10.0).round() as i64)
}

/// A line without a direction.
fn line(a: P, b: P) -> ((i64, i64), (i64, i64)) {
    let (x, y) = (at(a), at(b));
    if x <= y {
        (x, y)
    } else {
        (y, x)
    }
}

/// Pairs the free items of `a` and `b` that have the same key, one to one in their order. With `balanced` a key is
/// paired only when both sides have the same number of free items under it.
fn pass<A, B, K: Eq + Hash>(a: &[A], b: &[B], free: &mut (Vec<bool>, Vec<bool>), out: &mut Vec<(usize, usize)>, balanced: bool, ka: impl Fn(&A) -> Option<K>, kb: impl Fn(&B) -> Option<K>) {
    let mut left: HashMap<K, Vec<usize>> = HashMap::new();
    for (j, x) in b.iter().enumerate().filter(|(j, _)| free.1[*j]) {
        if let Some(k) = kb(x) {
            left.entry(k).or_default().push(j);
        }
    }
    let mut mine: HashMap<K, Vec<usize>> = HashMap::new();
    for (i, x) in a.iter().enumerate().filter(|(i, _)| free.0[*i]) {
        if let Some(k) = ka(x) {
            mine.entry(k).or_default().push(i);
        }
    }
    for (k, is) in mine {
        let Some(js) = left.get(&k) else { continue };
        if balanced && is.len() != js.len() {
            continue;
        }
        let mut js: VecDeque<usize> = js.iter().copied().collect();
        for i in is {
            let Some(j) = js.pop_front() else { break };
            free.0[i] = false;
            free.1[j] = false;
            out.push((i, j));
        }
    }
}

/// Pairs two lists of one kind of element: by `exact` first, then what is left in equal numbers by `loose`.
fn pair_kind<A, B, K: Eq + Hash, L: Eq + Hash>(
    a: &[A],
    b: &[B],
    exact_a: impl Fn(&A) -> Option<K>,
    exact_b: impl Fn(&B) -> Option<K>,
    loose_a: impl Fn(&A) -> Option<L>,
    loose_b: impl Fn(&B) -> Option<L>,
) -> Vec<(usize, usize)> {
    let mut free = (vec![true; a.len()], vec![true; b.len()]);
    let mut out = Vec::new();
    pass(a, b, &mut free, &mut out, false, exact_a, exact_b);
    pass(a, b, &mut free, &mut out, true, loose_a, loose_b);
    out
}

/// Is the terminal `d` the terminal `x` made a main terminal (or the other way round)? The symbol changes with the role.
fn promoted(d: &kxmodel::Placement, x: &kxmodel::Placement) -> bool {
    d.class == kxmodel::Class::Terminal && x.class == kxmodel::Class::Terminal && d.role != x.role
}

fn pair_sheet(a: &Sheet, b: &Sheet, hint: &Pairs<PlacementId>, link: &mut SheetLink, placements: &mut Pairs<PlacementId>) {
    pair_form(a, b, link);
    // devices: as the register had them, then by symbol, tag and place
    let mut free = (vec![true; a.devices.len()], vec![true; b.devices.len()]);
    let mut devices: Vec<(usize, usize)> = Vec::new();
    for (i, d) in a.devices.iter().enumerate() {
        let Some(tp) = d.placement.and_then(|p| hint.to_target(p)) else { continue };
        let Some(j) = b.devices.iter().position(|x| x.placement == Some(tp)) else { continue };
        let x = &b.devices[j];
        if free.1[j] && (x.symbol_name == d.symbol_name || promoted(d, x)) && (at(x.at) == at(d.at) || (!d.tag().is_empty() && x.tag() == d.tag())) {
            free.0[i] = false;
            free.1[j] = false;
            devices.push((i, j));
        }
    }
    let (da, db) = (&a.devices, &b.devices);
    pass(da, db, &mut free, &mut devices, false, |d| Some((d.symbol_name.clone(), d.tag(), at(d.at))), |d| Some((d.symbol_name.clone(), d.tag(), at(d.at))));
    pass(da, db, &mut free, &mut devices, false, |d| Some((d.symbol_name.clone(), at(d.at))), |d| Some((d.symbol_name.clone(), at(d.at))));
    pass(da, db, &mut free, &mut devices, false, |d| Some((d.symbol_name.clone(), d.tag())).filter(|k| !k.1.is_empty()), |d| Some((d.symbol_name.clone(), d.tag())).filter(|k| !k.1.is_empty()));
    pass(da, db, &mut free, &mut devices, true, |d| Some(d.symbol_name.clone()), |d| Some(d.symbol_name.clone()));
    for (i, j) in devices {
        pair_members(&da[i], &db[j], link);
        if let (Some(sp), Some(tp)) = (da[i].placement, db[j].placement) {
            placements.insert(sp, tp);
        }
    }
    let mut put = |ids: Vec<(ElementId, ElementId)>| ids.into_iter().for_each(|(s, t)| link.elements.insert(s, t));
    put(pair_kind(&a.wires, &b.wires, |w| Some(line(w.a, w.b)), |w| Some(line(w.a, w.b)), |_| Some(()), |_| Some(())).into_iter().map(|(i, j)| (a.wires[i].id, b.wires[j].id)).collect());
    put(pair_kind(&a.junctions, &b.junctions, |j| Some(at(j.at)), |j| Some(at(j.at)), |_| Some(()), |_| Some(())).into_iter().map(|(i, j)| (a.junctions[i].id, b.junctions[j].id)).collect());
    put(pair_kind(&a.texts, &b.texts, |t| Some((t.text.clone(), at(t.at))), |t| Some((t.text.clone(), at(t.at))), |t| Some(t.text.clone()), |t| Some(t.text.clone()))
        .into_iter()
        .map(|(i, j)| (a.texts[i].id, b.texts[j].id))
        .collect());
    put(pair_kind(&a.shapes, &b.shapes, |s| Some(shape_key(s)), |s| Some(shape_key(s)), |s| Some(format!("{:?}", s.kind)), |s| Some(format!("{:?}", s.kind)))
        .into_iter()
        .map(|(i, j)| (a.shapes[i].id, b.shapes[j].id))
        .collect());
    let spot = |t: &kxmodel::DevText| Some((t.text.clone(), t.at.map(at)));
    put(pair_kind(&a.loose_texts, &b.loose_texts, spot, spot, |_| Some(()), |_| Some(())).into_iter().map(|(i, j)| (a.loose_texts[i].id, b.loose_texts[j].id)).collect());
}

/// What a figure is, from its geometry.
fn shape_key(s: &kxmodel::Shape) -> String {
    let bbox = s.bbox.map(|b| (at([b[0], b[1]]), at([b[2], b[3]])));
    let ends = s.ends.map(|(x, y)| line(x, y));
    let points: Vec<(i64, i64)> = s.points.iter().map(|p| at(*p)).collect();
    format!("{:?}{bbox:?}{ends:?}{points:?}", s.kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_with_one_key_pair_in_their_order_and_a_balanced_pass_needs_equal_numbers() {
        let a = [1, 1, 2, 3];
        let b = [1, 2, 2, 4];
        let mut free = (vec![true; 4], vec![true; 4]);
        let mut out = Vec::new();
        pass(&a, &b, &mut free, &mut out, true, |x| Some(*x), |x| Some(*x));
        // key 1 is twice in `a` and once in `b`, key 2 once and twice: nothing is balanced
        assert!(out.is_empty());
        pass(&a, &b, &mut free, &mut out, false, |x| Some(*x), |x| Some(*x));
        out.sort();
        assert_eq!(out, vec![(0, 0), (2, 1)]);
        assert_eq!((free.0.clone(), free.1.clone()), (vec![false, true, false, true], vec![false, false, true, true]));
    }

    #[test]
    fn a_line_has_no_direction() {
        assert_eq!(line([0.0, 0.0], [5.0, 0.0]), line([5.0, 0.0], [0.0, 0.0]));
        assert_ne!(line([0.0, 0.0], [5.0, 0.0]), line([0.0, 0.0], [5.0, 1.0]));
    }
}
