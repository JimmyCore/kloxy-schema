//! What still differs between two stores of one project, through the id map.

use super::book::same_head;
use super::look::{near, near_pt, stroke_edits, text_look, text_look_edits, text_shape_differs};
use super::sheet::{items, move_of_text, paired, same_pose, same_shape, shape_shift, stroke_of};
use super::{IdMap, SheetLink, SyncStore};
use kxmodel::edit::{Appearance, Fill};
use kxmodel::{norm_tag, Devices, ElementId, Field, Known, Origin, PlacementId, PlacementInfo, Sheet, SheetId, Tagged};
use std::collections::{HashMap, HashSet};

/// What differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DifferenceKind {
    /// a sheet of the source the target has no counterpart of
    SheetMissing,
    /// a sheet of the target the source has none of
    SheetExtra,
    /// the sheets are paired but numbered differently: no operation renumbers a sheet
    SheetNumber,
    /// title, plant, place or index of a sheet
    Head,
    /// an element of the source with no counterpart in the target
    Missing,
    /// an element of the target the source has none of
    Extra,
    /// place or shape
    Geometry,
    /// what a text says (tag, pin name and other texts of a device, free texts)
    Text,
    /// how a text or line is drawn
    Look,
    Article,
    /// the way a device stands (turned, mirrored)
    Pose,
    /// the library symbol of a device
    Symbol,
    Class,
    /// the drawing order
    Order,
    /// the id of the placement in the register is not the one the map says
    Placement,
    /// the main symbol or device a view belongs to
    Master,
    /// plant, place or tag of a device in the register
    Register,
    /// an element the user locked in one store and not in the other
    Lock,
    /// an attribute one store holds and the other cannot take
    Attribute,
    /// a cabinet view, its device list or the ranges of its rails
    Cabinet,
}

/// One difference between the source and the target, named by what the source has.
#[derive(Clone, Debug, PartialEq)]
pub struct Difference {
    /// the number of the sheet in the source
    pub sheet: Option<i64>,
    /// the element in the source
    pub element: Option<ElementId>,
    pub kind: DifferenceKind,
    /// German, what exactly
    pub detail: String,
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(s) = self.sheet {
            write!(f, "Blatt {s}: ")?;
        }
        if let Some(e) = self.element {
            write!(f, "[{e}] ")?;
        }
        f.write_str(&self.detail)
    }
}

struct Out {
    sheet: Option<i64>,
    list: Vec<Difference>,
}

impl Out {
    fn add(&mut self, kind: DifferenceKind, element: Option<ElementId>, detail: impl Into<String>) {
        self.list.push(Difference { sheet: self.sheet, element, kind, detail: detail.into() });
    }
}

type LookMap = HashMap<ElementId, Appearance>;

/// What differs between the models of `source` and `target`, elements paired as `map` says: sheets, heads, the elements
/// of every sheet, the register. Empty when the target reads like the source.
pub fn differences<S: SyncStore, T: SyncStore>(source: &mut S, target: &mut T, map: &IdMap) -> Vec<Difference> {
    differences_in(source, target, map, None)
}

/// [`differences`] on the sheets numbered in `pages` only (all with `None`): the rest of both stores is not read.
pub fn differences_in<S: SyncStore, T: SyncStore>(source: &mut S, target: &mut T, map: &IdMap, pages: Option<&HashSet<i64>>) -> Vec<Difference> {
    let wanted = |n: i64| pages.is_none_or(|p| p.contains(&n));
    let mut o = Out { sheet: None, list: Vec::new() };
    // a target without a register (a sheet file of its own) has no placements to compare
    let registered = !target.devices().placements().is_empty();
    let tgt: Vec<(i64, SheetId)> = target.sheets().iter().filter_map(|i| target.open_sheet(i.number).map(|id| (i.number, id))).collect();
    for info in source.sheets().into_iter().filter(|i| wanted(i.number)) {
        o.sheet = Some(info.number);
        let Some(sid) = source.open_sheet(info.number) else { continue };
        let Some(link) = map.sheet(sid) else {
            o.add(DifferenceKind::SheetMissing, None, "Das Blatt fehlt im Ziel.");
            continue;
        };
        let Some((number, _)) = tgt.iter().find(|(_, t)| *t == link.target) else {
            o.add(DifferenceKind::SheetMissing, None, "Das Blatt fehlt im Ziel.");
            continue;
        };
        if *number != info.number {
            o.add(DifferenceKind::SheetNumber, None, format!("Im Ziel ist es das Blatt {number}."));
        }
        if let (Some(a), Some(b)) = (source.head(sid), target.head(link.target)) {
            if !same_head(&a, &b) {
                o.add(DifferenceKind::Head, None, format!("Kopf {a:?}, im Ziel {b:?}."));
            }
        }
        if let (Some(a), Some(b)) = (source.sheet(sid), target.sheet(link.target)) {
            sheet(&mut o, &a, &source.appearances(sid), &b, &target.appearances(link.target), link, registered.then_some(&map.placements));
        }
    }
    o.sheet = None;
    for (number, t) in tgt.iter().filter(|(n, _)| wanted(*n)) {
        if map.source_of(*t).is_none() {
            o.sheet = Some(*number);
            o.add(DifferenceKind::SheetExtra, None, "Das Blatt gibt es nur im Ziel.");
        }
    }
    o.sheet = None;
    register(&mut o, source, target, map, pages);
    o.sheet = None;
    cabinets(&mut o, source, target, map);
    o.list.retain(|d| d.sheet.is_none_or(wanted));
    o.list
}

/// Elements locked in one store and free in the other.
fn locks(o: &mut Out, a: &Sheet, b: &Sheet, link: &SheetLink) {
    for (s, t) in paired(a, b, link) {
        match (a.user_locked.contains(&s), b.user_locked.contains(&t)) {
            (true, false) => o.add(DifferenceKind::Lock, Some(s), "Das Element ist gesperrt, im Ziel nicht."),
            (false, true) => o.add(DifferenceKind::Lock, Some(s), "Das Element ist frei, im Ziel gesperrt."),
            _ => {}
        }
    }
}

fn sheet(o: &mut Out, a: &Sheet, la: &LookMap, b: &Sheet, lb: &LookMap, link: &SheetLink, pm: Option<&super::Pairs<PlacementId>>) {
    let target = |id: ElementId| link.elements.to_target(id);
    devices(o, a, la, b, lb, link, pm);
    locks(o, a, b, link);
    // wires
    for w in &a.wires {
        let Some(tw) = target(w.id).and_then(|t| b.wires.iter().find(|x| x.id == t)) else {
            o.add(DifferenceKind::Missing, Some(w.id), format!("Leitung {:?}–{:?} fehlt.", w.a, w.b));
            continue;
        };
        if !((near_pt(w.a, tw.a) && near_pt(w.b, tw.b)) || (near_pt(w.a, tw.b) && near_pt(w.b, tw.a))) {
            o.add(DifferenceKind::Geometry, Some(w.id), format!("Leitung {:?}–{:?}, im Ziel {:?}–{:?}.", w.a, w.b, tw.a, tw.b));
        }
        if !stroke_edits(&stroke_of(lb.get(&tw.id), tw.width), &stroke_of(la.get(&w.id), w.width)).is_empty() {
            o.add(DifferenceKind::Look, Some(w.id), "Strichstärke, Farbe oder Strichelung der Leitung.");
        }
    }
    // junctions
    for j in &a.junctions {
        match target(j.id).and_then(|t| b.junctions.iter().find(|x| x.id == t)) {
            None => o.add(DifferenceKind::Missing, Some(j.id), format!("Verbindungspunkt {:?} fehlt.", j.at)),
            Some(tj) if !near_pt(j.at, tj.at) => o.add(DifferenceKind::Geometry, Some(j.id), format!("Verbindungspunkt {:?}, im Ziel {:?}.", j.at, tj.at)),
            Some(_) => {}
        }
    }
    // free fields and fixed texts of the form
    for f in a.form_items.iter().filter(|f| super::sheet::written_form_text(f)) {
        let have = target(f.id).and_then(|x| b.form_items.iter().find(|y| y.id == x)).and_then(|y| y.text.clone()).unwrap_or_default();
        if have != f.text.clone().unwrap_or_default() {
            o.add(DifferenceKind::Text, Some(f.id), format!("Formularfeld «{}», im Ziel «{have}».", f.text.clone().unwrap_or_default()));
        }
    }
    // free texts
    for t in &a.texts {
        let Some(tt) = target(t.id).and_then(|x| b.texts.iter().find(|y| y.id == x)) else {
            o.add(DifferenceKind::Missing, Some(t.id), format!("Text «{}» fehlt.", t.text));
            continue;
        };
        if tt.text != t.text {
            o.add(DifferenceKind::Text, Some(t.id), format!("Text «{}», im Ziel «{}».", t.text, tt.text));
        }
        let (want, have) = (
            text_look(la.get(&t.id), t.size, t.bold, &t.font, la.get(&t.id).and_then(|x| x.text.as_ref()).and_then(|x| x.align)),
            text_look(lb.get(&tt.id), tt.size, tt.bold, &tt.font, lb.get(&tt.id).and_then(|x| x.text.as_ref()).and_then(|x| x.align)),
        );
        if !text_look_edits(&have, &want).is_empty() || text_shape_differs(&have, &want) {
            o.add(DifferenceKind::Look, Some(t.id), format!("Schrift des Texts «{}».", t.text));
        }
        let by = move_of_text(t.at, tt.at, want.align, la.get(&t.id).and_then(|x| x.text_box), lb.get(&tt.id).and_then(|x| x.text_box));
        if !near_pt(by, [0.0, 0.0]) {
            o.add(DifferenceKind::Geometry, Some(t.id), format!("Text «{}» steht bei {:?}, im Ziel bei {:?}.", t.text, t.at, tt.at));
        }
    }
    // figures and lines
    for s in &a.shapes {
        let Some(ts) = target(s.id).and_then(|x| b.shapes.iter().find(|y| y.id == x)) else {
            o.add(DifferenceKind::Missing, Some(s.id), format!("Figur {:?} fehlt.", s.kind));
            continue;
        };
        if !same_shape(s, ts) {
            o.add(DifferenceKind::Geometry, Some(s.id), format!("Figur {:?} liegt anders: {:?}.", s.kind, shape_shift(s, ts)));
        }
        if let (Some(w), Some(h)) = (la.get(&s.id), lb.get(&ts.id)) {
            if let (Some(ws), Some(hs)) = (&w.stroke, &h.stroke) {
                if !stroke_edits(hs, ws).is_empty() {
                    o.add(DifferenceKind::Look, Some(s.id), "Linie der Figur.");
                }
            }
            let filled = |f: Fill| !matches!(f, Fill::None);
            if w.fill != h.fill && (filled(w.fill) || filled(h.fill)) && !matches!(s.kind, kxmodel::ShapeKind::Line | kxmodel::ShapeKind::Arrow) {
                o.add(DifferenceKind::Look, Some(s.id), "Füllung der Figur.");
            }
        }
    }
    // placed symbols without a device
    for g in &a.graphics {
        let Some(tg) = target(g.id).and_then(|x| b.graphics.iter().find(|y| y.id == x)) else {
            o.add(DifferenceKind::Missing, Some(g.id), format!("Grafik «{}» fehlt.", g.symbol_name));
            continue;
        };
        if tg.symbol_name != g.symbol_name {
            o.add(DifferenceKind::Look, Some(g.id), format!("Grafik «{}», im Ziel «{}».", g.symbol_name, tg.symbol_name));
        }
        if !near_pt(g.at, tg.at) {
            o.add(DifferenceKind::Geometry, Some(g.id), format!("Grafik «{}» steht bei {:?}, im Ziel bei {:?}.", g.symbol_name, g.at, tg.at));
        }
        let around = |g: &kxmodel::Graphic| g.frame.map(|f| [f[0] - g.at[0], f[1] - g.at[1], f[2] - g.at[0], f[3] - g.at[1]]);
        if around(g).zip(around(tg)).is_some_and(|(x, y)| x.iter().zip(&y).any(|(p, q)| !near(*p, *q))) {
            o.add(DifferenceKind::Geometry, Some(g.id), format!("Grafik «{}» steht anders gedreht.", g.symbol_name));
        }
    }
    // device texts outside a group
    for t in &a.loose_texts {
        let Some(tt) = target(t.id).and_then(|x| b.loose_texts.iter().find(|y| y.id == x)) else {
            o.add(DifferenceKind::Missing, Some(t.id), format!("Gerätetext «{}» fehlt.", t.text));
            continue;
        };
        if tt.text != t.text {
            o.add(DifferenceKind::Text, Some(t.id), format!("Gerätetext «{}», im Ziel «{}».", t.text, tt.text));
        }
        if let (Some(x), Some(y)) = (t.at, tt.at) {
            if !near_pt(x, y) {
                o.add(DifferenceKind::Geometry, Some(t.id), format!("Gerätetext steht bei {x:?}, im Ziel bei {y:?}."));
            }
        }
    }
    attributes(o, a, b, link);
    // what only the target has
    let mapped = |id: ElementId| link.elements.to_source(id).is_some_and(|s| a.has(s));
    let extra = b
        .devices
        .iter()
        .map(|d| d.id)
        .chain(b.wires.iter().map(|w| w.id))
        .chain(b.junctions.iter().map(|j| j.id))
        .chain(b.texts.iter().map(|t| t.id))
        .chain(b.shapes.iter().map(|s| s.id))
        .chain(b.graphics.iter().map(|g| g.id))
        .chain(b.loose_texts.iter().map(|t| t.id));
    for id in extra.filter(|id| !mapped(*id)) {
        o.add(DifferenceKind::Extra, None, format!("Das Ziel hat ein Element [{id}], das die Quelle nicht hat."));
    }
    // drawing order of what both have
    let want: Vec<ElementId> = items(a).into_iter().filter_map(target).filter(|t| b.has(*t)).collect();
    let have: Vec<ElementId> = items(b).into_iter().filter(|t| want.contains(t)).collect();
    if want != have {
        o.add(DifferenceKind::Order, None, "Die Zeichenreihenfolge ist eine andere.");
    }
}

/// What the person set on the sheet, its conductors and its nets that no operation writes: the kind of the sheet, the
/// terminal line and bands, the cross-section and colour of a conductor, the name and kind of a potential.
fn attributes(o: &mut Out, a: &Sheet, b: &Sheet, link: &SheetLink) {
    let target = |id: ElementId| link.elements.to_target(id);
    if lost(&Some(a.kind), &Some(b.kind)) || lost(&a.terminal_line.clone(), &b.terminal_line.clone()) || lost(&a.bands.clone(), &b.bands.clone()) {
        o.add(DifferenceKind::Attribute, None, "Art, Klemmenlinie oder Abstände des Blatts, die das Ziel nicht halten kann.");
    }
    for c in &a.conductors {
        let tc = target(c.id).and_then(|t| b.conductors.iter().find(|x| x.id == t));
        let (tx, tcol) = (tc.and_then(|x| x.attrs.cross_section_mm2), tc.and_then(|x| x.attrs.color));
        if lost(&c.attrs.cross_section_mm2, &tx) || lost(&c.attrs.color, &tcol) {
            o.add(DifferenceKind::Attribute, Some(c.id), "Querschnitt oder Farbe der Ader, die das Ziel nicht halten kann.");
        }
        // the cable ids differ between the stores: the target holds the core when it names one of the same name
        if let Some(k) = c.attrs.core.as_ref().filter(|k| k.origin == Origin::Set) {
            if tc.and_then(|x| x.attrs.core.as_ref()).is_none_or(|t| t.value.core != k.value.core) {
                o.add(DifferenceKind::Attribute, Some(c.id), format!("Ader {} am Leiter, die das Ziel nicht halten kann (dort ein Adersymbol zeichnen).", k.value.core));
            }
        }
    }
    for n in &a.nets {
        let Some(p) = n.potential.as_ref().filter(|p| p.name.origin == Origin::Set || p.kind.origin == Origin::Set) else { continue };
        let first = n.wires.first().copied();
        let there = first.and_then(target).and_then(|w| b.net_of(w)).and_then(|i| b.nets.get(i)).and_then(|n| n.potential.as_ref());
        if lost(&Some(p.name.clone()), &there.map(|t| t.name.clone())) || lost(&Some(p.kind), &there.map(|t| t.kind)) {
            o.add(DifferenceKind::Attribute, first, format!("Potential «{}» des Netzes, das das Ziel nicht halten kann.", p.name.value));
        }
    }
}

fn devices(o: &mut Out, a: &Sheet, la: &LookMap, b: &Sheet, lb: &LookMap, link: &SheetLink, pm: Option<&super::Pairs<PlacementId>>) {
    for d in &a.devices {
        let tag = d.tag();
        let Some(td) = link.elements.to_target(d.id).and_then(|t| b.devices.iter().find(|x| x.id == t)) else {
            o.add(DifferenceKind::Missing, Some(d.id), format!("Gerät {tag} fehlt."));
            continue;
        };
        if d.symbol_name != td.symbol_name {
            o.add(DifferenceKind::Symbol, Some(d.id), format!("Gerät {tag} hat das Symbol {}, im Ziel {}.", d.symbol_name, td.symbol_name));
        }
        if d.class != td.class {
            o.add(DifferenceKind::Class, Some(d.id), format!("Gerät {tag} ist {:?}, im Ziel {:?}.", d.class, td.class));
        }
        if !near_pt(d.at, td.at) {
            o.add(DifferenceKind::Geometry, Some(d.id), format!("Gerät {tag} steht bei {:?}, im Ziel bei {:?}.", d.at, td.at));
        } else if d.scale != td.scale {
            o.add(DifferenceKind::Pose, Some(d.id), format!("Gerät {tag} ist in {} % gezeichnet, im Ziel in {} %.", d.scale, td.scale));
        } else if !same_pose(td, d) {
            o.add(DifferenceKind::Pose, Some(d.id), format!("Gerät {tag} steht anders (gedreht oder gespiegelt)."));
        }
        if d.article.trim() != td.article.trim() {
            o.add(DifferenceKind::Article, Some(d.id), format!("Gerät {tag} hat den Artikel «{}», im Ziel «{}».", d.article, td.article));
        }
        if let (Some(sp), Some(pm)) = (d.placement, pm) {
            if pm.to_target(sp) != td.placement {
                o.add(DifferenceKind::Placement, Some(d.id), format!("Gerät {tag}: die Platzierung im Register ist nicht die der Zuordnung."));
            }
        }
        if d.pins.len() != td.pins.len() {
            o.add(DifferenceKind::Pose, Some(d.id), format!("Gerät {tag} hat {} Anschlüsse, im Ziel {}.", d.pins.len(), td.pins.len()));
        }
        let mut seen: HashMap<&Field, usize> = HashMap::new();
        for st in &d.texts {
            let k = seen.entry(&st.field).or_default();
            let nth = *k;
            *k += 1;
            let Some(tt) = td.texts.iter().filter(|t| t.field == st.field).nth(nth) else {
                o.add(DifferenceKind::Missing, Some(st.id), format!("Gerät {tag}: der Text {:?} fehlt.", st.field));
                continue;
            };
            if tt.text != st.text {
                o.add(DifferenceKind::Text, Some(st.id), format!("Gerät {tag}, {:?}: «{}», im Ziel «{}».", st.field, st.text, tt.text));
            }
            let want = text_look(la.get(&st.id), st.size, st.bold, &st.font, st.align);
            let have = text_look(lb.get(&tt.id), tt.size, tt.bold, &tt.font, tt.align);
            if !text_look_edits(&have, &want).is_empty() || text_shape_differs(&have, &want) {
                o.add(DifferenceKind::Look, Some(st.id), format!("Gerät {tag}: Schrift des Texts {:?}.", st.field));
            }
            if let (Some(w), Some(h), true) = (st.at, tt.at, st.field != Field::Pin) {
                let by = move_of_text(w, h, st.align, la.get(&st.id).and_then(|x| x.text_box), lb.get(&tt.id).and_then(|x| x.text_box));
                if !near_pt(by, [0.0, 0.0]) {
                    o.add(DifferenceKind::Geometry, Some(st.id), format!("Gerät {tag}: der Text {:?} steht bei {w:?}, im Ziel bei {h:?}.", st.field));
                }
            }
        }
    }
}

/// Has the source set a value the target does not hold as set?
fn lost<V: PartialEq>(source: &Option<Known<V>>, target: &Option<Known<V>>) -> bool {
    match (source, target) {
        (Some(s), t) if s.origin == Origin::Set => t.as_ref().is_none_or(|t| t.origin != Origin::Set || t.value != s.value),
        _ => false,
    }
}

/// Does the source hold an attribute of the placement, or of the cable its cable symbol shows, as set that the target
/// does not hold the same?
fn attributes_lost(s: &PlacementInfo, t: &PlacementInfo, src: &Devices, tgt: &Devices) -> bool {
    let cable = s.cable.and_then(|c| src.cable(c)).is_some_and(|c| {
        let t = t.cable.and_then(|x| tgt.cable(x)).map(|x| x.attrs.clone()).unwrap_or_default();
        let c = &c.attrs;
        lost(&c.article, &t.article) || lost(&c.text, &t.text) || lost(&c.cores, &t.cores) || lost(&c.cross_section_mm2, &t.cross_section_mm2) || lost(&c.shielded, &t.shielded)
    });
    let channel = s.channel.as_ref().is_some_and(|c| {
        let t = t.channel.clone().unwrap_or_default();
        lost(&c.address, &t.address) || lost(&c.class, &t.class) || lost(&c.signal, &t.signal)
    });
    lost(&s.terminal, &t.terminal) || cable || channel
}

/// The cabinet views of the source and their device lists in the target.
fn cabinets<S: SyncStore, T: SyncStore>(o: &mut Out, source: &mut S, target: &mut T, map: &IdMap) {
    let (src, tgt) = (source.cabinets(), target.cabinets());
    let devs = source.devices();
    o.sheet = None;
    for t in src.types.iter().filter(|t| !tgt.types.contains(t)) {
        o.add(DifferenceKind::Cabinet, None, format!("Die Maße des Typs {} sind im Ziel andere.", t.typ));
    }
    for sv in &src.views {
        o.sheet = devs.placement(sv.housing).map(|p| p.page);
        let Some((_, list, counts)) = super::cabinets::mapped(sv, map) else { continue };
        match tgt.view(&sv.place) {
            None => o.add(DifferenceKind::Cabinet, None, format!("Die Schaltschrank-Ansicht +{} fehlt im Ziel.", sv.place)),
            Some(t) if t.list != list || super::cabinets::counts(t) != counts => o.add(DifferenceKind::Cabinet, None, format!("Die Geräteliste von +{} ist im Ziel eine andere.", sv.place)),
            Some(_) => {}
        }
    }
}

/// Devices and cables of the register: tags, plant, place, numbered texts, views and attributes of the placements.
fn register<S: SyncStore, T: SyncStore>(o: &mut Out, source: &mut S, target: &mut T, map: &IdMap, pages: Option<&HashSet<i64>>) {
    let (src, tgt) = (source.devices(), target.devices());
    for sp in src.placements().iter().filter(|p| pages.is_none_or(|n| n.contains(&p.page))) {
        let Some(tp) = map.placements.to_target(sp.id).and_then(|t| tgt.placement(t)) else { continue };
        o.sheet = Some(sp.page);
        // the device on its sheet, for whoever wants to select it
        let element = source.open_sheet(sp.page).and_then(|s| source.sheet(s)).and_then(|m| m.devices.iter().find(|d| d.placement == Some(sp.id)).map(|d| d.id));
        if let (Some(a), Some(b)) = (src.tagged_of(sp.id), tgt.tagged_of(tp.id)) {
            let what = if matches!(a, Tagged::Cable(_)) { "Kabel" } else { "Gerät" };
            if matches!(a, Tagged::Cable(_)) != matches!(b, Tagged::Cable(_)) {
                o.add(DifferenceKind::Register, element, format!("{what} {} ist im Ziel kein {what}.", a.tag()));
            } else if norm_tag(a.tag()) != norm_tag(b.tag()) {
                o.add(DifferenceKind::Register, element, format!("{what} {} heisst im Ziel {}.", a.tag(), b.tag()));
            } else if (a.plant().trim(), a.place().trim()) != (b.plant().trim(), b.place().trim()) {
                o.add(DifferenceKind::Register, element, format!("{what} {}: Anlage und Ort sind {:?}, im Ziel {:?}.", a.tag(), (a.plant(), a.place()), (b.plant(), b.place())));
            }
        }
        for n in sp.texts.iter().chain(&tp.texts).map(|t| t.0) {
            if sp.text(n).trim() != tp.text(n).trim() {
                o.add(DifferenceKind::Text, element, format!("Text {n} der Platzierung {}: «{}», im Ziel «{}».", sp.id, sp.text(n), tp.text(n)));
            }
        }
        let master = sp.master.filter(|m| *m != sp.id).and_then(|m| map.placements.to_target(m));
        if master != tp.master.filter(|m| *m != tp.id) {
            o.add(DifferenceKind::Master, element, format!("Platzierung {} gehört im Ziel zu einem anderen Hauptsymbol.", sp.id));
        }
        if attributes_lost(sp, tp, &src, &tgt) {
            o.add(DifferenceKind::Attribute, element, format!("Eine Angabe zur Platzierung {}, die das Ziel nicht halten kann.", sp.id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_value_the_person_set_can_be_lost() {
        let set = |v: i32| Some(Known::set(v));
        let stored = |v: i32| Some(Known::stored(v));
        assert!(lost(&set(1), &None), "the target holds nothing");
        assert!(lost(&set(1), &stored(1)), "the target holds it, but not as set");
        assert!(lost(&set(1), &set(2)));
        assert!(!lost(&set(1), &set(1)));
        assert!(!lost(&stored(1), &None), "what a format stores itself is read again, not lost");
        assert!(!lost::<i32>(&None, &None));
    }

    #[test]
    fn a_difference_names_its_sheet_and_element() {
        let d = Difference { sheet: Some(102), element: Some(ElementId::from_u32(7)), kind: DifferenceKind::Missing, detail: "Leitung fehlt.".into() };
        assert_eq!(d.to_string(), "Blatt 102: [7] Leitung fehlt.");
    }
}
