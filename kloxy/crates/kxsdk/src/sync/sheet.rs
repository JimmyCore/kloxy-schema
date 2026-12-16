//! One sheet: the elements of the target are made like those of the source.
//!
//! Order of the work: what the source no longer has is deleted, then the devices (placed, moved, turned, their texts
//! set and drawn), then wires, junctions, free texts and figures (changed in place where an operation fits, made again
//! where none does), at last the drawing order.

use super::look::{near, near_pt, stroke_edits, text_look, text_look_edits};
use super::{Pairs, Run, SheetLink, SyncStore, Tally};
use kxmodel::edit::{Appearance, Edit, Figure, Fill, Look, Splice, Stroke, Turn, Wires};
use kxmodel::follow::WireEdit;
use kxmodel::form::FREE_FIELD;
use kxmodel::{Align, Class, ElementId, Field, FormKind, Graphic, Placement, PlacementId, Shape, ShapeKind, Sheet, SheetId, P};
use std::collections::{HashMap, HashSet};

type LookMap = HashMap<ElementId, Appearance>;

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

/// Makes the sheet of the target that `link` names like `a`.
pub(super) fn sync_sheet<T: SyncStore>(run: &mut Run<T>, a: &Sheet, la: &LookMap, link: &mut SheetLink, placements: &mut Pairs<PlacementId>) {
    let tid = link.target;
    let Some(b) = run.t.sheet(tid) else { return };
    pair_form(a, &b, link);
    pair_by_placement(a, &b, link, placements);
    delete_extra(run, a, link);
    devices(run, a, la, link, placements);
    wires(run, a, la, link);
    junctions(run, a, link);
    texts(run, a, la, link);
    form_texts(run, a, link);
    shapes(run, a, la, link);
    graphics(run, a, link);
    loose_texts(run, a, link);
    order(run, a, link);
    locks(run, a, link);
}

/// Pairs the parts of the form that are not paired yet, in the order they have: a sheet made on the same form has the
/// same parts.
pub(super) fn pair_form(a: &Sheet, b: &Sheet, link: &mut SheetLink) {
    let src: Vec<ElementId> = a.form.iter().copied().filter(|e| link.elements.to_target(*e).is_none()).collect();
    let tgt: Vec<ElementId> = b.form.iter().copied().filter(|e| link.elements.to_source(*e).is_none()).collect();
    if src.len() == tgt.len() {
        src.into_iter().zip(tgt).for_each(|(s, t)| link.elements.insert(s, t));
    }
}

/// Pairs a device of the source whose element is new with the device of the target that is its placement in the register:
/// a store that gives a device new elements when it is drawn again keeps its placement.
fn pair_by_placement(a: &Sheet, b: &Sheet, link: &mut SheetLink, placements: &Pairs<PlacementId>) {
    for d in &a.devices {
        if link.elements.to_target(d.id).is_some_and(|t| b.has(t)) {
            continue;
        }
        let Some(tp) = d.placement.and_then(|p| placements.to_target(p)) else { continue };
        let Some(td) = b.devices.iter().find(|x| x.placement == Some(tp)) else { continue };
        if link.elements.to_source(td.id).is_some_and(|s| a.has(s)) {
            continue;
        }
        pair_members(d, td, link);
    }
}

/// Deletes what the target has and the source has not.
fn delete_extra<T: SyncStore>(run: &mut Run<T>, a: &Sheet, link: &mut SheetLink) {
    let tid = link.target;
    let Some(b) = run.t.sheet(tid) else { return };
    let kept = |t: ElementId| link.elements.to_source(t).is_some_and(|s| a.has(s));
    let mut gone: Vec<ElementId> = Vec::new();
    for d in b.devices.iter().filter(|d| !kept(d.id)) {
        run.breaks |= d.class == Class::Break;
        gone.push(d.id);
    }
    gone.extend(b.wires.iter().map(|w| w.id).filter(|i| !kept(*i)));
    gone.extend(b.junctions.iter().map(|j| j.id).filter(|i| !kept(*i)));
    gone.extend(b.texts.iter().map(|t| t.id).filter(|i| !kept(*i)));
    gone.extend(b.shapes.iter().map(|s| s.id).filter(|i| !kept(*i)));
    gone.extend(b.graphics.iter().map(|g| g.id).filter(|i| !kept(*i)));
    gone.extend(b.loose_texts.iter().map(|t| t.id).filter(|i| !kept(*i)));
    if gone.is_empty() {
        return;
    }
    run.apply(Tally::Delete, Edit::Delete { sheet: tid, ids: gone });
    if let Some(b) = run.t.sheet(tid) {
        link.elements.retain(|_, t| b.has(t));
    }
}

/// The device of the target that starts with element `first`.
fn device_at<T: SyncStore>(run: &Run<T>, sheet: SheetId, first: ElementId) -> Option<Placement> {
    run.t.sheet(sheet)?.devices.iter().find(|d| d.id == first).cloned()
}

fn devices<T: SyncStore>(run: &mut Run<T>, a: &Sheet, la: &LookMap, link: &mut SheetLink, placements: &mut Pairs<PlacementId>) {
    let tid = link.target;
    for d in &a.devices {
        let Some(b) = run.t.sheet(tid) else { return };
        let first = link.elements.to_target(d.id).filter(|t| b.devices.iter().any(|x| x.id == *t));
        let first = match first {
            Some(f) => f,
            None => match create_device(run, d, link) {
                Some(f) => f,
                None => continue,
            },
        };
        let first = redraw(run, d, link, first);
        fit_device(run, tid, d, la, first);
        if let (Some(sp), Some(tp)) = (d.placement, device_at(run, tid, first).and_then(|x| x.placement)) {
            placements.insert(sp, tp);
        }
    }
}

/// Places a device like `d` where it stands, laid on top: the wires of the source are made as wires of their own.
fn create_device<T: SyncStore>(run: &mut Run<T>, d: &Placement, link: &mut SheetLink) -> Option<ElementId> {
    let tid = link.target;
    // a view takes its tag from its main symbol when it is joined to it; placed with a tag it would hang on whatever has that tag
    let tag = Some(d.tag()).filter(|t| !t.is_empty() && d.role == kxmodel::Role::Main);
    let edit = Edit::Place { sheet: tid, symbol: run.o.symbol(&d.symbol_name), at: d.at, tag, turn: vec![], splice: Splice::Lay };
    let applied = run.apply(Tally::Create, edit)?;
    let b = run.t.sheet(tid)?;
    let td = b.devices.iter().find(|x| applied.new.contains(&x.id))?;
    pair_members(d, td, link);
    run.breaks |= d.class == Class::Break;
    let first = td.id;
    // a symbol that already shows the type leaves it out of the project record, where EWF keeps the type of a card or CPU
    if d.class == Class::PlcModule && d.role == kxmodel::Role::Main && !d.article.trim().is_empty() {
        run.apply(Tally::Text, Edit::SetArticle { sheet: tid, device: first, article: d.article.clone() });
    }
    Some(first)
}

/// Pairs the parts of two views of one device: by place when both have the same number of them, else symbol, pins and
/// texts by what they are.
pub(super) fn pair_members(a: &Placement, b: &Placement, link: &mut SheetLink) {
    if a.members.len() == b.members.len() {
        a.members.iter().zip(&b.members).for_each(|(s, t)| link.elements.insert(*s, *t));
        return;
    }
    link.elements.insert(a.symbol, b.symbol);
    a.pins.iter().zip(&b.pins).for_each(|(s, t)| link.elements.insert(s.id, t.id));
    let mut seen: HashMap<&Field, usize> = HashMap::new();
    for s in &a.texts {
        let k = seen.entry(&s.field).or_default();
        if let Some(t) = b.texts.iter().filter(|t| t.field == s.field).nth(*k) {
            link.elements.insert(s.id, t.id);
        }
        *k += 1;
    }
    link.elements.insert(a.id, b.id);
}

/// Do the pins of the placed device stand like those of `want`? Without pins the frame says.
pub(super) fn same_pose(have: &Placement, want: &Placement) -> bool {
    if want.pins.is_empty() {
        return match (have.frame, want.frame) {
            (Some(x), Some(y)) => near(x[2] - x[0], y[2] - y[0]) && near(x[3] - x[1], y[3] - y[1]),
            _ => true,
        };
    }
    have.pins.len() == want.pins.len() && have.pins.iter().zip(&want.pins).all(|(x, y)| near_pt(x.at, y.at))
}

/// Turns the device until it stands like `want`: the four turns, then the same mirrored. When none fits it is turned
/// back to where it was.
fn pose<T: SyncStore>(run: &mut Run<T>, sheet: SheetId, want: &Placement, first: ElementId) {
    let stands = |run: &Run<T>| device_at(run, sheet, first).is_some_and(|d| same_pose(&d, want));
    if stands(run) {
        return;
    }
    for mirrored in [false, true] {
        if mirrored {
            run.apply(Tally::Turn, Edit::Turn { sheet, ids: vec![first], turn: Turn::MirrorX });
            if stands(run) {
                return;
            }
        }
        for _ in 0..3 {
            run.apply(Tally::Turn, Edit::Turn { sheet, ids: vec![first], turn: Turn::Left });
            if stands(run) {
                return;
            }
        }
        run.apply(Tally::Turn, Edit::Turn { sheet, ids: vec![first], turn: Turn::Left });
    }
    run.apply(Tally::Turn, Edit::Turn { sheet, ids: vec![first], turn: Turn::MirrorX });
}

/// Draws the device with the symbol of the source when it has another: redrawn where it stands, else swapped. A swap makes
/// the device anew, so the ids of its parts are paired again; gives the first element of the device.
fn redraw<T: SyncStore>(run: &mut Run<T>, d: &Placement, link: &mut SheetLink, first: ElementId) -> ElementId {
    let sheet = link.target;
    let Some(td) = device_at(run, sheet, first) else { return first };
    if td.symbol_name == d.symbol_name {
        return first;
    }
    let symbol = run.o.symbol(&d.symbol_name);
    let redraw = Edit::Redraw { sheet, device: first, symbol: symbol.clone() };
    if run.try_apply(Tally::Restyle, &redraw).is_err() {
        let swap = Edit::Swap { sheet, device: first, symbol };
        if let Err(error) = run.try_apply(Tally::Recreate, &swap) {
            run.refused(&swap, error);
            return first;
        }
    }
    // the device that is where it was, by its placement in the register
    let now = run.t.sheet(sheet).and_then(|m| m.devices.iter().find(|x| x.placement.is_some() && x.placement == td.placement).cloned());
    match now {
        Some(x) => {
            pair_members(d, &x, link);
            x.id
        }
        None => first,
    }
}

/// Is a text of this field set from the tag of its device (so that a view takes it from its main symbol)?
fn derived(role: kxmodel::Role, field: &Field) -> bool {
    *field == Field::Tag && role != kxmodel::Role::Main
}

/// Makes the device that starts with `first` in the target stand, read and look like `d`: place, pose, article, the
/// texts and pin names, the look and place of the texts.
fn fit_device<T: SyncStore>(run: &mut Run<T>, sheet: SheetId, d: &Placement, la: &LookMap, first: ElementId) {
    let Some(td) = device_at(run, sheet, first) else { return };
    if !near_pt(td.at, d.at) {
        run.apply(Tally::Move, Edit::Move { sheet, ids: vec![first], by: sub(d.at, td.at), wires: Wires::Stay });
    }
    if device_at(run, sheet, first).is_some_and(|td| td.scale != d.scale) {
        run.apply(Tally::Restyle, Edit::Scale { sheet, device: first, percent: d.scale });
    }
    pose(run, sheet, d, first);
    let Some(td) = device_at(run, sheet, first) else { return };
    if td.article.trim() != d.article.trim() {
        run.apply(Tally::Text, Edit::SetArticle { sheet, device: first, article: d.article.clone() });
    }
    let Some(td) = device_at(run, sheet, first) else { return };
    // the texts, by field and the place among those of the field
    let mut seen: HashMap<&Field, usize> = HashMap::new();
    let mut pairs = Vec::new();
    for st in &d.texts {
        let k = seen.entry(&st.field).or_default();
        let nth = *k;
        *k += 1;
        let Some(tt) = td.texts.iter().filter(|t| t.field == st.field).nth(nth) else { continue };
        pairs.push((st, tt.id));
        if tt.text == st.text || derived(d.role, &st.field) {
            continue;
        }
        let edit = match (&st.field, nth) {
            (Field::Tag, 0) => Edit::SetTag { sheet, device: first, tag: st.text.clone() },
            (Field::Type, 0) => Edit::SetArticle { sheet, device: first, article: st.text.clone() },
            (Field::Pin, _) => Edit::SetPinName { sheet, pin: tt.id, name: st.text.clone() },
            _ => Edit::SetText { sheet, text: tt.id, to: st.text.clone() },
        };
        run.apply(Tally::Text, edit);
    }
    // looks, then places: setting a text fits its frame
    let lb = run.looks(sheet);
    let Some(td) = device_at(run, sheet, first) else { return };
    for (st, id) in &pairs {
        let Some(tt) = td.texts.iter().find(|t| t.id == *id) else { continue };
        let want = text_look(la.get(&st.id), st.size, st.bold, &st.font, st.align);
        let have = text_look(lb.get(id), tt.size, tt.bold, &tt.font, tt.align);
        for look in text_look_edits(&have, &want) {
            run.apply(Tally::Restyle, Edit::Restyle { sheet, ids: vec![*id], look });
        }
    }
    let lb = run.looks(sheet);
    let Some(td) = device_at(run, sheet, first) else { return };
    for (st, id) in pairs.iter().filter(|(st, _)| st.field != Field::Pin) {
        let (Some(want), Some(tt)) = (st.at, td.texts.iter().find(|t| t.id == *id)) else { continue };
        let Some(have) = tt.at else { continue };
        let by = move_of_text(want, have, st.align, la.get(&st.id).and_then(|a| a.text_box), lb.get(id).and_then(|a| a.text_box));
        if !near_pt(by, [0.0, 0.0]) {
            run.apply(Tally::Move, Edit::MoveParts { sheet, ids: vec![*id], by, wires: Wires::Stay });
        }
    }
}

/// How far a text moves to stand where it should. A text justified right or in the middle is fitted to its words: it
/// keeps the edge it is set on, not its corner.
pub(super) fn move_of_text(want: P, have: P, align: Option<Align>, want_box: Option<[f64; 4]>, have_box: Option<[f64; 4]>) -> P {
    let mut by = sub(want, have);
    if let (Some(o), Some(b)) = (want_box, have_box) {
        match align {
            Some(Align::Right) => by[0] = o[2] - b[2],
            Some(Align::Center) => by[0] = (o[0] + o[2]) / 2.0 - (b[0] + b[2]) / 2.0,
            _ => {}
        }
    }
    by
}

/// The stroke of an element as the store draws it, else a line of the model's width.
pub(super) fn stroke_of(app: Option<&Appearance>, width: f64) -> Stroke {
    app.and_then(|a| a.stroke.clone()).unwrap_or(Stroke { width, ..Stroke::default() })
}

/// Sets the looks of a line in the target that differ from the source's.
fn restyle_line<T: SyncStore>(run: &mut Run<T>, sheet: SheetId, id: ElementId, have: Stroke, want: &Stroke) {
    for look in stroke_edits(&have, want) {
        run.apply(Tally::Restyle, Edit::Restyle { sheet, ids: vec![id], look });
    }
}

fn wires<T: SyncStore>(run: &mut Run<T>, a: &Sheet, la: &LookMap, link: &mut SheetLink) {
    let tid = link.target;
    let Some(mut b) = run.t.sheet(tid) else { return };
    let lb = run.looks(tid);
    for w in &a.wires {
        let want = stroke_of(la.get(&w.id), w.width);
        let tw = link.elements.to_target(w.id).and_then(|t| b.wires.iter().find(|x| x.id == t)).cloned();
        let Some(tw) = tw else {
            let edit = Edit::AddWires { sheet: tid, pieces: vec![(w.a, w.b)], stroke: Some(want), junctions: false };
            // adding a wire leaves the others as they are: the sheet read before still finds them
            if let Some(new) = run.apply(Tally::Create, edit).and_then(|x| x.new.first().copied()) {
                link.elements.insert(w.id, new);
            }
            continue;
        };
        let same = (near_pt(w.a, tw.a) && near_pt(w.b, tw.b)) || (near_pt(w.a, tw.b) && near_pt(w.b, tw.a));
        if !same {
            let (da, db) = (sub(w.a, tw.a), sub(w.b, tw.b));
            let edit = if near_pt(da, db) {
                (Tally::Move, Edit::Move { sheet: tid, ids: vec![tw.id], by: da, wires: Wires::Stay })
            } else {
                let plan = WireEdit { change: vec![(tw.id, [w.a[0], w.a[1], w.b[0], w.b[1]])], ..WireEdit::default() };
                (Tally::Restyle, Edit::Rewire { sheet: tid, plan, junctions: false })
            };
            run.apply(edit.0, edit.1);
            b = match run.t.sheet(tid) {
                Some(b) => b,
                None => return,
            };
        }
        restyle_line(run, tid, tw.id, stroke_of(lb.get(&tw.id), tw.width), &want);
    }
}

fn junctions<T: SyncStore>(run: &mut Run<T>, a: &Sheet, link: &mut SheetLink) {
    let tid = link.target;
    // adding or moving a junction leaves the others as they are: the sheet is read once
    let Some(b) = run.t.sheet(tid) else { return };
    for j in &a.junctions {
        match link.elements.to_target(j.id).and_then(|t| b.junctions.iter().find(|x| x.id == t)) {
            None => {
                if let Some(new) = run.apply(Tally::Create, Edit::AddJunction { sheet: tid, at: j.at }).and_then(|x| x.new.first().copied()) {
                    link.elements.insert(j.id, new);
                }
            }
            Some(tj) if !near_pt(tj.at, j.at) => {
                let (id, by) = (tj.id, sub(j.at, tj.at));
                run.apply(Tally::Move, Edit::Move { sheet: tid, ids: vec![id], by, wires: Wires::Stay });
            }
            Some(_) => {}
        }
    }
}

fn texts<T: SyncStore>(run: &mut Run<T>, a: &Sheet, la: &LookMap, link: &mut SheetLink) {
    let tid = link.target;
    for t in &a.texts {
        let Some(b) = run.t.sheet(tid) else { return };
        let want = text_look(la.get(&t.id), t.size, t.bold, &t.font, la.get(&t.id).and_then(|x| x.text.as_ref()).and_then(|x| x.align));
        let id = match link.elements.to_target(t.id).and_then(|x| b.texts.iter().find(|y| y.id == x)) {
            Some(tt) => {
                if tt.text != t.text {
                    run.apply(Tally::Text, Edit::SetFreeText { sheet: tid, text: tt.id, to: t.text.clone() });
                }
                tt.id
            }
            None => {
                let Some(new) = run.apply(Tally::Create, Edit::AddText { sheet: tid, at: t.at, text: t.text.clone(), size: t.size }).and_then(|x| x.new.first().copied()) else { continue };
                link.elements.insert(t.id, new);
                new
            }
        };
        let lb = run.looks(tid);
        // the width of the frame it wraps in
        if let (Some(w), Some(h)) = (la.get(&t.id).and_then(|x| x.text_box), lb.get(&id).and_then(|x| x.text_box)) {
            if (w[2] - w[0] - (h[2] - h[0])).abs() > 0.5 {
                run.apply(Tally::Restyle, Edit::Resize { sheet: tid, id, size: [w[2] - w[0], w[3] - w[1]] });
            }
        }
        let lb = run.looks(tid);
        let Some(b) = run.t.sheet(tid) else { return };
        let Some(tt) = b.texts.iter().find(|x| x.id == id) else { continue };
        let have = text_look(lb.get(&id), tt.size, tt.bold, &tt.font, lb.get(&id).and_then(|x| x.text.as_ref()).and_then(|x| x.align));
        for look in text_look_edits(&have, &want) {
            run.apply(Tally::Restyle, Edit::Restyle { sheet: tid, ids: vec![id], look });
        }
        let Some(b) = run.t.sheet(tid) else { return };
        let Some(tt) = b.texts.iter().find(|x| x.id == id) else { continue };
        let lb = run.looks(tid);
        let by = move_of_text(t.at, tt.at, want.align, la.get(&t.id).and_then(|x| x.text_box), lb.get(&id).and_then(|x| x.text_box));
        if !near_pt(by, [0.0, 0.0]) {
            run.apply(Tally::Move, Edit::Move { sheet: tid, ids: vec![id], by, wires: Wires::Stay });
        }
    }
}

/// Does a form part hold text that someone wrote: a free field or a fixed text (translated)? The data fields follow the
/// book.
pub(super) fn written_form_text(f: &kxmodel::FormItem) -> bool {
    f.kind == FormKind::Field(FREE_FIELD.into()) || (f.kind == FormKind::Other && f.text.is_some())
}

/// Makes the free fields and the fixed texts of the form of the target show what those of the source show.
fn form_texts<T: SyncStore>(run: &mut Run<T>, a: &Sheet, link: &SheetLink) {
    let tid = link.target;
    for f in a.form_items.iter().filter(|f| written_form_text(f)) {
        let Some(b) = run.t.sheet(tid) else { return };
        let Some(t) = link.elements.to_target(f.id).and_then(|x| b.form_items.iter().find(|y| y.id == x)) else { continue };
        let want = f.text.clone().unwrap_or_default();
        if t.text.clone().unwrap_or_default() != want {
            run.apply(Tally::Text, Edit::SetText { sheet: tid, text: t.id, to: want });
        }
    }
}

/// How far a figure moved, when it moved without changing shape.
pub(super) fn shape_shift(a: &Shape, b: &Shape) -> Option<P> {
    if a.kind != b.kind {
        return None;
    }
    let all_near = |d: &[P]| d.windows(2).all(|w| near_pt(w[0], w[1]));
    if let (Some((a0, a1)), Some((b0, b1))) = (a.ends, b.ends) {
        let d = [sub(b0, a0), sub(b1, a1)];
        return all_near(&d).then_some(d[0]);
    }
    if a.points.len() == b.points.len() && !a.points.is_empty() {
        let d: Vec<P> = a.points.iter().zip(&b.points).map(|(x, y)| sub(*y, *x)).collect();
        return all_near(&d).then_some(d[0]);
    }
    match (a.bbox, b.bbox) {
        (Some(x), Some(y)) => {
            let d = [sub([y[0], y[1]], [x[0], x[1]]), sub([y[2], y[3]], [x[2], x[3]])];
            all_near(&d).then_some(d[0])
        }
        _ => None,
    }
}

/// The figure a shape draws as, from how the store draws it or else from its geometry.
fn figure_of(s: &Shape, app: Option<&Appearance>) -> Option<Figure> {
    if let Some(f) = app.and_then(|a| a.figure.clone()) {
        return Some(f);
    }
    let corners = s.bbox.map(|b| ([b[0], b[1]], [b[2], b[3]]));
    match s.kind {
        ShapeKind::Rect => corners.map(|(a, b)| Figure::Rect { a, b }),
        ShapeKind::RoundRect => corners.map(|(a, b)| Figure::RoundRect { a, b }),
        ShapeKind::Oval => corners.map(|(a, b)| Figure::Oval { a, b }),
        ShapeKind::Poly => (s.points.len() >= 2).then(|| Figure::Polygon(s.points.clone())),
        ShapeKind::Arrow => s.ends.map(|(from, to)| Figure::Arrow { from, to }),
        ShapeKind::Line | ShapeKind::Arc => None,
    }
}

/// A new shape like `s`: a line or a figure with its stroke and fill; `None` when it is not one the operations draw.
fn add_shape(sheet: SheetId, s: &Shape, app: Option<&Appearance>) -> Option<Edit> {
    if s.kind == ShapeKind::Line {
        let (from, to) = s.ends?;
        let stroke = app.and_then(|a| a.stroke.clone()).unwrap_or(Stroke { width: 0.25, ..Stroke::default() });
        return Some(Edit::AddLine { sheet, from, to, stroke });
    }
    let figure = figure_of(s, app)?;
    let stroke = stroke_of(app, 0.25);
    let fill = match (s.filled, app.map(|a| a.fill).unwrap_or(Fill::None)) {
        (false, _) => Fill::None,
        (true, Fill::None) => Fill::Paper,
        (true, f) => f,
    };
    Some(Edit::AddShape { sheet, figure, stroke, fill })
}

fn shapes<T: SyncStore>(run: &mut Run<T>, a: &Sheet, la: &LookMap, link: &mut SheetLink) {
    let tid = link.target;
    for s in &a.shapes {
        let Some(b) = run.t.sheet(tid) else { return };
        let app = la.get(&s.id);
        let ts = link.elements.to_target(s.id).and_then(|t| b.shapes.iter().find(|x| x.id == t)).cloned();
        let mut made = false;
        let id = match ts {
            Some(ts) => match shape_shift(&ts, s) {
                Some(by) if near_pt(by, [0.0, 0.0]) => Some(ts.id),
                Some(by) => {
                    run.apply(Tally::Move, Edit::Move { sheet: tid, ids: vec![ts.id], by, wires: Wires::Stay });
                    Some(ts.id)
                }
                None if same_shape(s, &ts) => Some(ts.id),
                None => {
                    // no operation changes the geometry of a figure: made again
                    let Some(edit) = add_shape(tid, s, app) else { continue };
                    run.apply(Tally::Delete, Edit::Delete { sheet: tid, ids: vec![ts.id] });
                    link.elements.remove_target(ts.id);
                    made = true;
                    run.apply(Tally::Recreate, edit).and_then(|x| x.new.first().copied())
                }
            },
            None => {
                let Some(edit) = add_shape(tid, s, app) else { continue };
                made = true;
                run.apply(Tally::Create, edit).and_then(|x| x.new.first().copied())
            }
        };
        let Some(id) = id else { continue };
        link.elements.insert(s.id, id);
        if made {
            continue;
        }
        // the look of one that was there
        let lb = run.looks(tid);
        let (Some(want), Some(have)) = (app, lb.get(&id)) else { continue };
        if let (Some(w), Some(h)) = (&want.stroke, &have.stroke) {
            restyle_line(run, tid, id, h.clone(), w);
        }
        let filled = |f: Fill| !matches!(f, Fill::None);
        if want.fill != have.fill && (filled(want.fill) || filled(have.fill)) && !matches!(s.kind, ShapeKind::Line | ShapeKind::Arrow) {
            run.apply(Tally::Restyle, Edit::Restyle { sheet: tid, ids: vec![id], look: Look::Fill(want.fill) });
        }
    }
}

/// The outline of a graphic around its insertion point: what stays when it moves.
fn graphic_frame(g: &Graphic) -> Option<[f64; 4]> {
    g.frame.map(|f| [f[0] - g.at[0], f[1] - g.at[1], f[2] - g.at[0], f[3] - g.at[1]])
}

/// Does the graphic stand like `want` (its outline around its insertion point)? Without an outline it does.
fn same_graphic_pose(have: &Graphic, want: &Graphic) -> bool {
    match (graphic_frame(have), graphic_frame(want)) {
        (Some(x), Some(y)) => x.iter().zip(&y).all(|(p, q)| near(*p, *q)),
        _ => true,
    }
}

fn graphic_at<T: SyncStore>(run: &Run<T>, sheet: SheetId, id: ElementId) -> Option<Graphic> {
    run.t.sheet(sheet)?.graphics.iter().find(|g| g.id == id).cloned()
}

/// Turns the graphic until it stands like `want`: the four turns, then the same mirrored. When none fits it is turned
/// back to where it was.
fn graphic_pose<T: SyncStore>(run: &mut Run<T>, sheet: SheetId, want: &Graphic, id: ElementId) {
    let stands = |run: &Run<T>| graphic_at(run, sheet, id).is_some_and(|g| same_graphic_pose(&g, want));
    if stands(run) {
        return;
    }
    for mirrored in [false, true] {
        if mirrored {
            run.apply(Tally::Turn, Edit::Turn { sheet, ids: vec![id], turn: Turn::MirrorX });
            if stands(run) {
                return;
            }
        }
        for _ in 0..3 {
            run.apply(Tally::Turn, Edit::Turn { sheet, ids: vec![id], turn: Turn::Left });
            if stands(run) {
                return;
            }
        }
        run.apply(Tally::Turn, Edit::Turn { sheet, ids: vec![id], turn: Turn::Left });
    }
    run.apply(Tally::Turn, Edit::Turn { sheet, ids: vec![id], turn: Turn::MirrorX });
}

/// Placed symbols without a device: placed where the target has none, drawn again when the symbol differs, turned and
/// moved to stand like the source's.
fn graphics<T: SyncStore>(run: &mut Run<T>, a: &Sheet, link: &mut SheetLink) {
    let tid = link.target;
    for g in &a.graphics {
        let Some(b) = run.t.sheet(tid) else { return };
        let mut have = link.elements.to_target(g.id).and_then(|t| b.graphics.iter().find(|x| x.id == t)).cloned();
        if let Some(h) = have.as_ref().filter(|h| h.symbol_name != g.symbol_name) {
            // an operation cannot change the symbol of a graphic: made again
            run.apply(Tally::Delete, Edit::Delete { sheet: tid, ids: vec![h.id] });
            link.elements.remove_target(h.id);
            have = None;
        }
        let placed = have.is_none();
        let id = match have {
            Some(h) => h.id,
            None => {
                let edit = Edit::Place { sheet: tid, symbol: run.o.symbol(&g.symbol_name), at: g.at, tag: None, turn: vec![], splice: Splice::Lay };
                let Some(new) = run.apply(Tally::Create, edit).and_then(|x| x.new.first().copied()) else { continue };
                new
            }
        };
        link.elements.insert(g.id, id);
        graphic_pose(run, tid, g, id);
        let Some(now) = graphic_at(run, tid, id) else { continue };
        if !placed && !near_pt(now.at, g.at) {
            run.apply(Tally::Move, Edit::Move { sheet: tid, ids: vec![id], by: sub(g.at, now.at), wires: Wires::Stay });
        }
    }
}

/// Are two shapes the same drawing?
pub(super) fn same_shape(a: &Shape, b: &Shape) -> bool {
    shape_shift(a, b).is_some_and(|d| near_pt(d, [0.0, 0.0]))
}

fn loose_texts<T: SyncStore>(run: &mut Run<T>, a: &Sheet, link: &mut SheetLink) {
    let tid = link.target;
    for t in &a.loose_texts {
        let Some(b) = run.t.sheet(tid) else { return };
        let Some(tt) = link.elements.to_target(t.id).and_then(|x| b.loose_texts.iter().find(|y| y.id == x)) else { continue };
        let id = tt.id;
        if tt.text != t.text {
            run.apply(Tally::Text, Edit::SetText { sheet: tid, text: id, to: t.text.clone() });
        }
        let Some(tt) = run.t.sheet(tid).and_then(|b| b.loose_texts.iter().find(|y| y.id == id).cloned()) else { continue };
        if let (Some(want), Some(have)) = (t.at, tt.at) {
            if !near_pt(want, have) {
                run.apply(Tally::Move, Edit::MoveParts { sheet: tid, ids: vec![id], by: sub(want, have), wires: Wires::Stay });
            }
        }
    }
}

/// The element that stands for an element in the drawing order: a device for each of its parts.
fn item_of(m: &Sheet, id: ElementId) -> Option<ElementId> {
    match m.what(id) {
        kxmodel::What::Device { dev, .. } => m.devices.get(*dev).map(|d| d.id),
        kxmodel::What::Wire(_) | kxmodel::What::Line(_) | kxmodel::What::Junction(_) | kxmodel::What::Text(_) | kxmodel::What::Shape(_) | kxmodel::What::Graphic(_) | kxmodel::What::Loose(_) => {
            Some(id)
        }
        _ => None,
    }
}

/// The items of a sheet in drawing order, each once.
pub(super) fn items(m: &Sheet) -> Vec<ElementId> {
    let mut seen = HashSet::new();
    m.order.iter().filter_map(|id| item_of(m, *id)).filter(|i| seen.insert(*i)).collect()
}

/// Brings the elements that are out of order to the front, in the order the source has them.
/// The elements of both sides that are paired and not the form, as source and target.
pub(super) fn paired<'a>(a: &'a Sheet, b: &'a Sheet, link: &'a SheetLink) -> impl Iterator<Item = (ElementId, ElementId)> + 'a {
    a.order.iter().filter(|s| !a.is_form(**s)).filter_map(|s| link.elements.to_target(*s).filter(|t| b.has(*t) && !b.is_form(*t)).map(|t| (*s, t)))
}

/// Locks in the target what the source has locked, and unlocks what the source has not.
fn locks<T: SyncStore>(run: &mut Run<T>, a: &Sheet, link: &SheetLink) {
    let tid = link.target;
    let Some(b) = run.t.sheet(tid) else { return };
    let (mut on, mut off) = (Vec::new(), Vec::new());
    for (s, t) in paired(a, &b, link) {
        match (a.user_locked.contains(&s), b.user_locked.contains(&t)) {
            (true, false) => on.push(t),
            (false, true) => off.push(t),
            _ => {}
        }
    }
    for (ids, flag) in [(on, true), (off, false)] {
        if !ids.is_empty() {
            run.apply(Tally::Lock, Edit::SetLock { sheet: tid, ids, on: flag });
        }
    }
}

fn order<T: SyncStore>(run: &mut Run<T>, a: &Sheet, link: &SheetLink) {
    let tid = link.target;
    let Some(b) = run.t.sheet(tid) else { return };
    let want: Vec<ElementId> = items(a).into_iter().filter_map(|s| link.elements.to_target(s)).filter(|t| b.has(*t)).collect();
    let have: Vec<ElementId> = items(&b).into_iter().filter(|t| want.contains(t)).collect();
    let Some(from) = want.iter().zip(&have).position(|(x, y)| x != y) else { return };
    for id in &want[from..] {
        run.apply(Tally::Reorder, Edit::Order { sheet: tid, ids: vec![*id], front: true });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(id: u32, b: [f64; 4]) -> Shape {
        Shape { id: ElementId::from_u32(id), kind: ShapeKind::Rect, bbox: Some(b), ends: None, points: vec![], filled: false }
    }

    #[test]
    fn only_the_text_someone_wrote_in_a_form_is_synced() {
        let part = |kind: FormKind, text: Option<&str>| kxmodel::FormItem { id: ElementId::from_u32(1), kind, text: text.map(str::to_string), bbox: None };
        assert!(written_form_text(&part(FormKind::Field(FREE_FIELD.into()), None)), "a free field, empty or not");
        assert!(written_form_text(&part(FormKind::Other, Some("Projekt"))), "a fixed text, translated");
        assert!(!written_form_text(&part(FormKind::Other, None)), "a frame");
        assert!(!written_form_text(&part(FormKind::Field("Pge_num".into()), Some("3"))), "a data field follows the book");
    }

    #[test]
    fn a_figure_that_moved_without_changing_shape_is_a_shift() {
        let (a, b) = (rect(1, [0.0, 0.0, 10.0, 5.0]), rect(2, [3.0, 4.0, 13.0, 9.0]));
        assert_eq!(shape_shift(&a, &b), Some([3.0, 4.0]));
        assert_eq!(shape_shift(&a, &rect(3, [3.0, 4.0, 15.0, 9.0])), None);
        assert!(same_shape(&a, &rect(4, [0.0, 0.0, 10.0, 5.0])));
    }

    #[test]
    fn a_line_shifts_by_both_ends() {
        let line = |a: P, b: P| Shape { id: ElementId::from_u32(1), kind: ShapeKind::Line, bbox: None, ends: Some((a, b)), points: vec![], filled: false };
        assert_eq!(shape_shift(&line([0.0, 0.0], [5.0, 0.0]), &line([1.0, 1.0], [6.0, 1.0])), Some([1.0, 1.0]));
        assert_eq!(shape_shift(&line([0.0, 0.0], [5.0, 0.0]), &line([1.0, 1.0], [9.0, 1.0])), None);
    }

    #[test]
    fn a_text_justified_on_an_edge_keeps_that_edge() {
        let (want, have) = ([10.0, 5.0], [8.0, 4.0]);
        let (o, b) = ([10.0, 5.0, 30.0, 8.0], [8.0, 4.0, 20.0, 7.0]);
        assert_eq!(move_of_text(want, have, None, Some(o), Some(b)), [2.0, 1.0]);
        assert_eq!(move_of_text(want, have, Some(Align::Right), Some(o), Some(b)), [10.0, 1.0]);
        assert_eq!(move_of_text(want, have, Some(Align::Center), Some(o), Some(b)), [6.0, 1.0]);
    }

    #[test]
    fn a_figure_is_added_by_its_geometry_and_a_line_never_as_thick_as_a_wire() {
        let s = rect(1, [0.0, 0.0, 10.0, 5.0]);
        assert!(matches!(add_shape(SheetId::from_u32(1), &s, None), Some(Edit::AddShape { figure: Figure::Rect { .. }, .. })));
        let arc = Shape { kind: ShapeKind::Arc, ..rect(2, [0.0, 0.0, 1.0, 1.0]) };
        assert!(add_shape(SheetId::from_u32(1), &arc, None).is_none());
        let line = Shape { kind: ShapeKind::Line, ends: Some(([0.0, 0.0], [4.0, 0.0])), ..rect(3, [0.0, 0.0, 4.0, 0.0]) };
        let Some(Edit::AddLine { stroke, .. }) = add_shape(SheetId::from_u32(1), &line, None) else { panic!("a line") };
        assert!(!stroke.reads_as_wire());
    }
}
