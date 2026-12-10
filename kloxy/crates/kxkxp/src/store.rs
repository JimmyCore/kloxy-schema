//! A kloxy project as a store of model operations: the operations change the sheet files, the model follows from them
//! (`crate::model`). What the store cannot do yet it refuses with a German message.

use crate::file::{self, Item, Part, SheetFile};
use crate::{map, model, Folder};
use kxmodel::edit::{Applied, Edit, EditError, Figure, Look, Store, Stroke, Wires};
use kxmodel::graph::{junction_points, unkey, PageGraph};
use kxmodel::{ElementId, Sheet, SheetId, P};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// The font a new free text gets.
pub const TEXT_FONT: &str = "Helvetica";

pub struct Project {
    pub folder: Folder,
    /// models of the sheets as they are now, by sheet id
    models: Mutex<HashMap<u32, Arc<Sheet>>>,
}

fn refused(what: &str) -> EditError {
    EditError::Refused(format!("{what} kann ein kloxy-Projekt noch nicht."))
}

/// Box of two corners, x0, y0, x1, y1.
fn corners(a: P, b: P) -> file::Rect {
    [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
}

fn bbox(points: &[P]) -> Option<file::Rect> {
    let (first, rest) = points.split_first()?;
    Some(rest.iter().fold([first[0], first[1], first[0], first[1]], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]))
}

/// The box a figure covers: an arc the whole ellipse it is a quarter of.
fn outline(f: &Figure) -> Option<file::Rect> {
    match f {
        Figure::Rect { a, b } | Figure::RoundRect { a, b } | Figure::Oval { a, b } | Figure::Arrow { from: a, to: b } => Some(corners(*a, *b)),
        Figure::Arc { from: a, to: b } => {
            let (rx, ry) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
            let c = [a[0], b[1]];
            Some([c[0] - rx, c[1] - ry, c[0] + rx, c[1] + ry])
        }
        Figure::Polygon(points) => bbox(points),
    }
}

fn shift(p: &mut P, by: P) {
    p[0] += by[0];
    p[1] += by[1];
}

fn shift_rect(r: &mut Option<file::Rect>, by: P) {
    if let Some(r) = r {
        *r = [r[0] + by[0], r[1] + by[1], r[2] + by[0], r[3] + by[1]];
    }
}

fn shift_figure(f: &mut file::Figure, by: P) {
    match f {
        file::Figure::Rect { a, b } | file::Figure::RoundRect { a, b } | file::Figure::Oval { a, b } => {
            shift(a, by);
            shift(b, by);
        }
        file::Figure::Arc { from, to } | file::Figure::Arrow { from, to } => {
            shift(from, by);
            shift(to, by);
        }
        file::Figure::Polygon { points } => points.iter_mut().for_each(|p| shift(p, by)),
    }
}

fn shift_part(p: &mut Part, by: P) {
    match p {
        Part::Frame { outline, .. } | Part::Symbol { outline, .. } | Part::Other { outline, .. } => shift_rect(outline, by),
        Part::Text { at, outline, .. } => {
            if let Some(a) = at {
                shift(a, by);
            }
            shift_rect(outline, by);
        }
        Part::Pin { at, label, outline, .. } | Part::Port { at, label, outline, .. } => {
            shift(at, by);
            if let Some(a) = label.as_mut().and_then(|l| l.at.as_mut()) {
                shift(a, by);
            }
            shift_rect(outline, by);
        }
    }
}

fn shift_item(i: &mut Item, by: P) {
    match i {
        Item::Wire { a, b, .. } => {
            shift(a, by);
            shift(b, by);
        }
        Item::Line { a, b, outline, .. } => {
            shift(a, by);
            shift(b, by);
            shift_rect(outline, by);
        }
        Item::Junction { at, .. } | Item::Text { at, .. } => shift(at, by),
        Item::Shape { figure, outline, .. } => {
            shift_figure(figure, by);
            shift_rect(outline, by);
        }
        Item::DeviceText { at, .. } => {
            if let Some(a) = at {
                shift(a, by);
            }
        }
        Item::Form { outline, .. } | Item::Table { outline, .. } => shift_rect(outline, by),
        Item::Device(d) => {
            shift(&mut d.at, by);
            shift_rect(&mut d.outline, by);
            shift_rect(&mut d.frame, by);
            d.parts.iter_mut().for_each(|p| shift_part(p, by));
        }
        Item::Other { .. } => {}
    }
}

/// Where each element is: the item, and for a part the device it belongs to.
struct Index {
    /// element id → (place in `items`, part of a device)
    at: HashMap<u32, (usize, bool)>,
}

impl Index {
    fn of(f: &SheetFile) -> Index {
        let mut at = HashMap::new();
        for (k, i) in f.items.iter().enumerate() {
            match i {
                Item::Device(d) => {
                    at.insert(d.id, (k, true));
                    for p in &d.parts {
                        at.insert(p.id(), (k, true));
                    }
                }
                other => {
                    at.insert(other.id(), (k, false));
                }
            }
        }
        Index { at }
    }

    /// The items of `ids`, each device whole; refuses an id that is not there.
    fn items(&self, ids: &[ElementId]) -> Result<BTreeSet<usize>, EditError> {
        ids.iter().map(|id| self.at.get(&id.as_u32()).map(|(k, _)| *k).ok_or(EditError::NoElement(*id))).collect()
    }
}

/// The ids an item covers: a device with all its parts.
fn ids_of(i: &Item) -> Vec<u32> {
    match i {
        Item::Device(d) => {
            let mut v: Vec<u32> = d.parts.iter().map(Part::id).collect();
            if !v.contains(&d.id) {
                v.push(d.id);
            }
            v
        }
        other => vec![other.id()],
    }
}

/// Is the element locked with the form?
fn locked(i: &Item) -> bool {
    match i {
        Item::Form { .. } => true,
        Item::Table { locked, .. } => *locked,
        Item::Device(d) => d.locked,
        _ => false,
    }
}

fn add(f: &mut SheetFile, make: impl FnOnce(u32) -> Item) -> u32 {
    let id = f.head.next_id;
    f.head.next_id += 1;
    f.items.push(make(id));
    f.head.order.push(id);
    id
}

fn text_look(size: f64) -> file::TextLook {
    file::TextLook { size_pt: size, font: TEXT_FONT.into(), bold: false, italic: false, color: "#000000".into(), align: None }
}

/// Changes a stroke by a look; `false` when the look is not one of a line.
fn restyle_stroke(s: &mut file::Stroke, look: &Look) -> bool {
    match look {
        Look::LineWidth(w) => s.width_pt = *w,
        Look::LineColor(c) => s.color = map::color_rec(*c),
        Look::Dash(d) => s.dash_pt = d.clone(),
        _ => return false,
    }
    true
}

/// Changes a text look by a look; `false` when the look is not one of a text.
fn restyle_text(t: &mut file::TextLook, look: &Look) -> bool {
    match look {
        Look::TextSize(v) => t.size_pt = *v,
        Look::TextColor(c) => t.color = map::color_rec(*c),
        Look::Font(n) => t.font = n.clone(),
        Look::Bold(b) => t.bold = *b,
        Look::Italic(b) => t.italic = *b,
        Look::Align(a) => t.align = Some(map::align_rec(*a)),
        _ => return false,
    }
    true
}

/// A part of a device takes the looks of a text: its own text, or the name at a pin or port.
fn restyle_part(p: &mut Part, look: &Look) {
    match p {
        Part::Text { look: t, .. } => {
            restyle_text(t, look);
        }
        Part::Pin { label: Some(l), .. } | Part::Port { label: Some(l), .. } => {
            restyle_text(&mut l.look, look);
        }
        _ => {}
    }
}

fn restyle_item(i: &mut Item, look: &Look) {
    match i {
        Item::Wire { stroke, .. } | Item::Line { stroke, .. } => {
            restyle_stroke(stroke, look);
        }
        Item::Shape { stroke, fill, .. } => {
            if let Look::Fill(f) = look {
                *fill = map::fill_rec(*f);
            } else {
                restyle_stroke(stroke, look);
            }
        }
        Item::Text { look: t, .. } | Item::DeviceText { look: t, .. } => {
            restyle_text(t, look);
        }
        Item::Device(d) => d.parts.iter_mut().for_each(|p| restyle_part(p, look)),
        Item::Junction { .. } | Item::Form { .. } | Item::Table { .. } | Item::Other { .. } => {}
    }
}

impl Project {
    pub fn new(folder: Folder) -> Project {
        Project { folder, models: Mutex::new(HashMap::new()) }
    }

    /// Reads every sheet, so [`Store::sheet`] answers for all of them.
    pub fn load_all(&mut self) -> Result<(), crate::io::ReadError> {
        let ids: Vec<u32> = self.folder.data.project.sheets.iter().map(|s| s.id).collect();
        for id in ids {
            self.folder.sheet(id)?;
        }
        Ok(())
    }

    /// Drops every cached model (the register changed, which every sheet reads).
    pub(crate) fn forget_all(&self) {
        self.models.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    fn forget(&self, sheet: u32) {
        self.models.lock().unwrap_or_else(|e| e.into_inner()).remove(&sheet);
    }

    fn run(f: &mut SheetFile, placements: &mut Vec<file::PlacementRec>, edit: &Edit) -> Result<(), EditError> {
        match edit {
            Edit::AddWire { from, to, stroke, .. } => Self::wires(f, &[(*from, *to)], stroke.as_ref(), true),
            Edit::AddWires { pieces, stroke, junctions, .. } => Self::wires(f, pieces, stroke.as_ref(), *junctions),
            Edit::AddLine { from, to, stroke, .. } => {
                let (a, b, stroke) = (*from, *to, map::stroke_rec(stroke));
                add(f, |id| Item::Line { id, a, b, stroke, outline: Some(corners(a, b)) });
                Ok(())
            }
            Edit::AddJunction { at, .. } => {
                let at = *at;
                add(f, |id| Item::Junction { id, at });
                Ok(())
            }
            Edit::AddText { at, text, size, .. } => {
                let (at, text, look) = (*at, text.clone(), text_look(*size));
                add(f, |id| Item::Text { id, at, text, look, placement: None });
                Ok(())
            }
            Edit::AddShape { figure, stroke, fill, .. } => {
                if matches!(figure, Figure::Polygon(p) if p.len() < 2) {
                    return Err(EditError::Refused("Die Figur braucht mindestens zwei Punkte.".into()));
                }
                let (outline, figure, stroke, fill) = (outline(figure), map::figure_rec(figure), map::stroke_rec(stroke), map::fill_rec(*fill));
                add(f, |id| Item::Shape { id, figure, stroke, fill, outline });
                Ok(())
            }
            Edit::Move { ids, by, wires, .. } => {
                if !matches!(wires, Wires::Stay) {
                    return Err(refused("Leitungen beim Verschieben mitziehen"));
                }
                let items = Index::of(f).items(ids)?;
                let number = f.head.number;
                let header = map::header(&f.head.header);
                for k in items {
                    shift_item(&mut f.items[k], *by);
                    // a placement moved: its location in the register follows
                    if let Item::Device(d) = &f.items[k] {
                        if let Some(p) = d.placement.and_then(|id| placements.iter_mut().find(|p| p.id == id)) {
                            p.location = format!("{number}.{}", header.path_at(d.at[0]));
                        }
                    }
                }
                Ok(())
            }
            Edit::Restyle { ids, look, .. } => {
                // a part of a device changes alone, as in EWF, not the whole device
                let named: HashSet<u32> = ids.iter().map(|i| i.as_u32()).collect();
                let items = Index::of(f).items(ids)?;
                for k in &items {
                    if let Item::Wire { stroke, .. } | Item::Line { stroke, .. } = &f.items[*k] {
                        let mut after = stroke.clone();
                        restyle_stroke(&mut after, look);
                        let wire = |s: &file::Stroke| map::stroke(s).reads_as_wire();
                        if matches!(f.items[*k], Item::Wire { .. }) != wire(&after) {
                            return Err(kxmodel::edit::wire_kind_change());
                        }
                    }
                }
                for k in items {
                    match &mut f.items[k] {
                        Item::Device(d) => d.parts.iter_mut().filter(|p| named.contains(&p.id())).for_each(|p| restyle_part(p, look)),
                        i => restyle_item(i, look),
                    }
                }
                Ok(())
            }
            Edit::Order { ids, front, .. } => {
                let index = Index::of(f);
                let items = index.items(ids)?;
                let moving: HashSet<u32> = items.iter().flat_map(|k| ids_of(&f.items[*k])).collect();
                let is_locked: HashSet<u32> = f.items.iter().filter(|i| locked(i)).flat_map(ids_of).collect();
                let (moved, rest): (Vec<u32>, Vec<u32>) = f.head.order.iter().partition(|id| moving.contains(id));
                // locked form elements stay behind everything
                let first_free = if *front { rest.len() } else { rest.iter().position(|id| !is_locked.contains(id)).unwrap_or(rest.len()) };
                let mut order = rest;
                let tail = order.split_off(first_free);
                order.extend(moved);
                order.extend(tail);
                f.head.order = order;
                Ok(())
            }
            Edit::Delete { ids, .. } => {
                let register = placements;
                let items = Index::of(f).items(ids)?;
                let gone: HashSet<u32> = items.iter().flat_map(|k| ids_of(&f.items[*k])).collect();
                let placements: HashSet<i64> = items.iter().filter_map(|k| if let Item::Device(d) = &f.items[*k] { d.placement } else { None }).collect();
                let pins: Vec<P> = items
                    .iter()
                    .filter_map(|k| if let Item::Device(d) = &f.items[*k] { Some(d) } else { None })
                    .flat_map(|d| d.parts.iter().filter_map(|p| if let Part::Pin { at, .. } = p { Some(*at) } else { None }))
                    .collect();
                for k in items.iter().rev() {
                    f.items.remove(*k);
                }
                f.head.order.retain(|id| !gone.contains(id));
                Self::close_gaps(f, &pins);
                if !placements.is_empty() {
                    register.retain(|p| !placements.contains(&p.id));
                    // every link to a deleted placement goes with it
                    let keep = |x: &i64| !placements.contains(x);
                    for p in register.iter_mut() {
                        p.partner = p.partner.filter(keep);
                        p.master = p.master.filter(keep);
                        p.card = p.card.filter(keep);
                        for s in p.slots.iter_mut() {
                            s.placement = s.placement.filter(keep);
                        }
                    }
                }
                Ok(())
            }
            Edit::SetFreeText { text, to, .. } => {
                let index = Index::of(f);
                match index.at.get(&text.as_u32()) {
                    None => Err(EditError::NoElement(*text)),
                    Some((k, false)) => match &mut f.items[*k] {
                        Item::Text { text: t, .. } => {
                            *t = to.clone();
                            Ok(())
                        }
                        _ => Err(EditError::WrongElement(*text, "kein freier Text")),
                    },
                    Some(_) => Err(EditError::WrongElement(*text, "kein freier Text")),
                }
            }
            Edit::Place { .. } => Err(refused("Symbole setzen")),
            Edit::Turn { .. } => Err(refused("Drehen und Spiegeln")),
            Edit::SetTag { .. } | Edit::SetArticle { .. } | Edit::SetPinName { .. } | Edit::SetDeviceText { .. } => Err(refused("Gerätetexte ändern")),
            #[allow(unreachable_patterns)]
            _ => Err(refused("Diese Operation")),
        }
    }

    /// A device that sat in a wire leaves no gap: the pieces on both sides of its removed `pins` join into one.
    fn close_gaps(f: &mut SheetFile, pins: &[P]) {
        let at: HashMap<u32, usize> = f.items.iter().enumerate().map(|(k, i)| (i.id(), k)).collect();
        let (slots, ends): (Vec<usize>, Vec<(P, P)>) = f
            .head
            .order
            .iter()
            .filter_map(|id| at.get(id))
            .filter_map(|k| match &f.items[*k] {
                Item::Wire { a, b, .. } | Item::Line { a, b, .. } => Some((*k, (*a, *b))),
                _ => None,
            })
            .unzip();
        let mut gone = HashSet::new();
        for (i, j, (a, b)) in kxmodel::graph::gap_joins(&ends, pins) {
            match &mut f.items[slots[i]] {
                Item::Wire { a: x, b: y, .. } => (*x, *y) = (a, b),
                Item::Line { a: x, b: y, outline, .. } => {
                    (*x, *y) = (a, b);
                    *outline = Some(corners(a, b));
                }
                _ => {}
            }
            gone.insert(f.items[slots[j]].id());
        }
        f.items.retain(|i| !gone.contains(&i.id()));
        f.head.order.retain(|id| !gone.contains(id));
    }

    /// Wire pieces in order; with `junctions` the dots for all of them after the last, by the rule of the nets.
    fn wires(f: &mut SheetFile, pieces: &[(P, P)], stroke: Option<&Stroke>, junctions: bool) -> Result<(), EditError> {
        let stroke = map::stroke_rec(&stroke.cloned().unwrap_or_default());
        let mut new = Vec::new();
        for (a, b) in pieces {
            let (a, b, stroke) = (*a, *b, stroke.clone());
            new.push(ElementId::from_u32(add(f, |id| Item::Wire { id, a, b, stroke, potential: None, conductor: None })));
        }
        if junctions {
            let g = PageGraph::build(crate::nets::input(f));
            for p in junction_points(&g, &[], &HashSet::new(), &new) {
                let at = unkey(p);
                add(f, |id| Item::Junction { id, at });
            }
        }
        Ok(())
    }
}

impl Store for Project {
    fn apply(&mut self, edit: &Edit) -> Result<Applied, EditError> {
        let sheet = edit.sheet();
        let id = sheet.as_u32();
        let (f, data) = self.folder.sheet_and_data(id).map_err(|_| EditError::NoSheet(sheet))?;
        // work on copies: a refused operation leaves the project as it was
        let (mut work, mut register) = (f.clone(), data.placements.clone());
        Self::run(&mut work, &mut register, edit)?;
        let from = f.head.next_id;
        let new = work.head.order.iter().filter(|i| **i >= from).map(|i| ElementId::from_u32(*i)).collect();
        *f = work;
        data.placements = register;
        self.forget(id);
        Ok(Applied { new })
    }

    fn sheet(&self, sheet: SheetId) -> Option<Arc<Sheet>> {
        let id = sheet.as_u32();
        let mut models = self.models.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = models.get(&id) {
            return Some(m.clone());
        }
        let m = Arc::new(model::sheet(self.folder.loaded(id)?, &self.folder.data));
        models.insert(id, m.clone());
        Some(m)
    }
}
