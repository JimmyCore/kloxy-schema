//! Every model operation keeps the invariants of the sheet, also in random sequences; a refused operation changes
//! nothing. The invariants are read from the public model, the EWF checks compare the session with a fresh read.

use kxewf::doc::Doc;
use kxewf::library::{Library, SymbolFile};
use kxewf::session::store::definition;
use kxewf::session::Session;
use kxmodel::edit::{Edit, Figure, Fill, Look, Rgb, Store, Stroke, Symbol, Turn, Wires};
use kxmodel::{Align, ElementId, Field, Placement, Sheet, SheetId, What, P};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Checks what must hold for every sheet, whatever store made it. The first violation comes back as text.
fn model_invariants(m: &Sheet) -> Result<(), String> {
    let ids: HashSet<ElementId> = m.order.iter().copied().collect();
    if ids.len() != m.order.len() {
        return Err("an id appears twice in the drawing order".into());
    }
    if m.index.len() != m.order.len() || m.order.iter().enumerate().any(|(i, id)| m.index.get(id) != Some(&i)) {
        return Err("the index does not match the drawing order".into());
    }
    if m.what.len() != m.order.len() {
        return Err(format!("{} what-entries for {} elements", m.what.len(), m.order.len()));
    }
    if let Some(top) = m.order.iter().max() {
        if m.next_id <= *top {
            return Err(format!("next_id {} is not above the highest id {}", m.next_id, top));
        }
    }

    // every entry points to its place in the list, and the list entry has the id back
    for (id, what) in m.order.iter().zip(&m.what) {
        let back = |found: Option<ElementId>, list: &str| match found {
            Some(f) if f == *id => Ok(()),
            _ => Err(format!("{id} is {what:?} but that place of {list} holds {found:?}")),
        };
        match what {
            What::Wire(i) => back(m.wires.get(*i).map(|x| x.id), "wires")?,
            What::Line(i) | What::Shape(i) => back(m.shapes.get(*i).map(|x| x.id), "shapes")?,
            What::Junction(i) => back(m.junctions.get(*i).map(|x| x.id), "junctions")?,
            What::Text(i) => back(m.texts.get(*i).map(|x| x.id), "texts")?,
            What::Loose(i) => back(m.loose_texts.get(*i).map(|x| x.id), "loose_texts")?,
            What::Device { dev, .. } => match m.devices.get(*dev) {
                Some(d) if d.contains(*id) => {}
                other => return Err(format!("{id} is part of device place {dev} but it holds {:?}", other.map(|d| d.id))),
            },
            What::Form => {
                if !m.is_form(*id) {
                    return Err(format!("{id} is form but not listed in form"));
                }
            }
            What::Table | What::Other => {}
        }
    }
    // every element of a list is in the order and points back
    let listed = |what: &str, ids: Vec<(ElementId, What)>| -> Result<(), String> {
        for (id, w) in ids {
            if !m.has(id) || *m.what(id) != w {
                return Err(format!("{what} {id} is not in the drawing order as {w:?} (it is {:?})", m.what(id)));
            }
        }
        Ok(())
    };
    listed("wire", m.wires.iter().enumerate().map(|(i, x)| (x.id, What::Wire(i))).collect())?;
    listed("junction", m.junctions.iter().enumerate().map(|(i, x)| (x.id, What::Junction(i))).collect())?;
    listed("text", m.texts.iter().enumerate().map(|(i, x)| (x.id, What::Text(i))).collect())?;
    listed("loose text", m.loose_texts.iter().enumerate().map(|(i, x)| (x.id, What::Loose(i))).collect())?;
    for (i, s) in m.shapes.iter().enumerate() {
        if !matches!(m.what(s.id), What::Line(j) | What::Shape(j) if *j == i) {
            return Err(format!("shape {} is not in the drawing order as shape {i} (it is {:?})", s.id, m.what(s.id)));
        }
    }

    // devices: members exist, the symbol is one of them, and each member points back
    let device = |d: &Placement, locked: bool| -> Result<(), String> {
        if !d.members.contains(&d.symbol) || !d.members.contains(&d.id) {
            return Err(format!("device {} lacks its symbol {} or itself among its members", d.id, d.symbol));
        }
        for member in &d.members {
            if !m.has(*member) {
                return Err(format!("member {member} of device {} is not on the sheet", d.id));
            }
            if !locked && m.device_of(*member).map(|x| x.id) != Some(d.id) {
                return Err(format!("member {member} of device {} points to {:?}", d.id, m.device_of(*member).map(|x| x.id)));
            }
        }
        if let Some(t) = d.texts.iter().find(|t| !d.members.contains(&t.id)) {
            return Err(format!("text {} of device {} is no member", t.id, d.id));
        }
        if let Some(p) = d.pins.iter().find(|p| !d.members.contains(&p.id)) {
            return Err(format!("pin {} of device {} is no member", p.id, d.id));
        }
        Ok(())
    };
    for d in &m.devices {
        device(d, false)?;
    }
    for d in &m.locked_devices {
        device(d, true)?;
    }
    let mut member_of: HashMap<ElementId, ElementId> = HashMap::new();
    for d in &m.devices {
        for member in &d.members {
            if let Some(other) = member_of.insert(*member, d.id) {
                return Err(format!("{member} is member of devices {other} and {}", d.id));
            }
        }
    }

    // nets: every wire piece in exactly one, every reference valid
    let wire_ids: HashSet<ElementId> = m.wires.iter().map(|x| x.id).collect();
    let junction_ids: HashSet<ElementId> = m.junctions.iter().map(|x| x.id).collect();
    let mut in_nets: HashMap<ElementId, usize> = HashMap::new();
    for (n, net) in m.nets.iter().enumerate() {
        for w in &net.wires {
            if !wire_ids.contains(w) {
                return Err(format!("net {n} holds {w}, which is no wire of the sheet"));
            }
            *in_nets.entry(*w).or_default() += 1;
            if m.net_of(*w) != Some(n) {
                return Err(format!("wire {w} is in net {n} but net_index says {:?}", m.net_of(*w)));
            }
        }
        for j in &net.junctions {
            if !junction_ids.contains(j) {
                return Err(format!("net {n} holds {j}, which is no junction of the sheet"));
            }
        }
        for p in &net.pins {
            if m.pin_at(*p).is_none() {
                return Err(format!("net {n} holds {p}, which is no pin of the sheet"));
            }
        }
        for c in &net.conductors {
            if m.conductors.get(*c).map(|c| c.net) != Some(n) {
                return Err(format!("net {n} lists conductor {c} that belongs to net {:?}", m.conductors.get(*c).map(|c| c.net)));
            }
        }
    }
    for w in &m.wires {
        match in_nets.get(&w.id) {
            Some(1) => {}
            other => return Err(format!("wire {} is in {other:?} nets, not exactly one", w.id)),
        }
    }
    for (id, n) in &m.net_index {
        if *n >= m.nets.len() {
            return Err(format!("net_index of {id} points to net {n} of {}", m.nets.len()));
        }
        if !m.has(*id) {
            return Err(format!("net_index holds {id}, which is not on the sheet"));
        }
    }
    let mut in_conductors: HashMap<ElementId, usize> = HashMap::new();
    for (i, c) in m.conductors.iter().enumerate() {
        let Some(net) = m.nets.get(c.net) else { return Err(format!("conductor {i} points to net {} of {}", c.net, m.nets.len())) };
        if !net.conductors.contains(&i) {
            return Err(format!("conductor {i} is not listed by its net {}", c.net));
        }
        for w in &c.wires {
            if !wire_ids.contains(w) {
                return Err(format!("conductor {i} holds {w}, which is no wire of the sheet"));
            }
            if !net.wires.contains(w) {
                return Err(format!("conductor {i} holds {w}, which its net {} does not", c.net));
            }
            *in_conductors.entry(*w).or_default() += 1;
        }
    }
    if let Some(w) = m.wires.iter().find(|w| in_conductors.get(&w.id) != Some(&1)) {
        return Err(format!("wire {} is in {:?} conductors, not exactly one", w.id, in_conductors.get(&w.id)));
    }
    Ok(())
}

/// The EWF side: the cached model is the model of a fresh read, and the bytes read back to the same bytes.
fn ewf_invariants(s: &Session, page: i64) -> Result<(), String> {
    let doc = s.doc(page).ok_or("sheet not loaded")?;
    let cached = s.model(page).ok_or("no model")?;
    let fresh = kxewf::model::sheet(doc);
    if *cached != fresh {
        return Err("the cached model differs from a model read fresh from the sheet".into());
    }
    let bytes = doc.to_bytes();
    let again = Doc::parse(&bytes).map_err(|e| format!("the bytes do not parse: {e:?}"))?;
    if again.to_bytes() != bytes {
        return Err("write, read, write gives other bytes".into());
    }
    Ok(())
}

fn invariants(s: &Session, page: i64) -> Result<(), String> {
    model_invariants(&*s.model(page).ok_or("no model")?)?;
    ewf_invariants(s, page)
}

/// Xorshift: small, seeded, the same sequence on every machine.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    fn pick<T: Clone>(&mut self, v: &[T]) -> Option<T> {
        (!v.is_empty()).then(|| v[self.below(v.len())].clone())
    }
}

/// What the generator draws its operations from.
struct World {
    sheet: SheetId,
    files: Vec<(String, SymbolFile)>,
}

const LIBRARY: &str = "MacSchema_Data/Bibliotheken/Elektrotechnik.ewl";

fn open(tag: &str, page: i64) -> (Session, World, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("invariants-{tag}"));
    let mut s = Session::open(p.path()).expect("sample project");
    s.ensure_loaded(page).unwrap();
    let lib = Library::open(&kxtest::vendor(LIBRARY));
    // the symbols the sheet already uses
    let mut names: Vec<String> = s.model(page).unwrap().devices.iter().map(|d| d.symbol_name.clone()).filter(|n| !n.is_empty()).collect();
    names.push("ETR016".into());
    names.sort();
    names.dedup();
    let files: Vec<(String, SymbolFile)> = names.into_iter().filter_map(|n| lib.find(&n).and_then(|f| SymbolFile::load(&f).ok()).map(|f| (n, f))).collect();
    assert!(!files.is_empty(), "no library symbol of the sheet found");
    let known: HashMap<String, SymbolFile> = files.iter().cloned().collect();
    s.symbol_lookup = Some(Arc::new(move |id: &str| known.get(id).cloned()));
    let sheet = s.sheet_id(page).unwrap();
    (s, World { sheet, files }, p)
}

fn describe(e: &Edit) -> String {
    match e {
        Edit::Place { symbol, at, tag, .. } => format!("Place {{ symbol: {} ({}), at: {at:?}, tag: {tag:?} }}", symbol.name(), if matches!(symbol, Symbol::Defined(_)) { "defined" } else { "named" }),
        other => format!("{other:?}"),
    }
}

/// A point on the grid inside the page, away from the frame.
fn spot(r: &mut Rng, area: [f64; 4]) -> P {
    let cells = |lo: f64, hi: f64| (((hi - lo - 60.0) / 10.0).floor() as usize).max(1);
    let x = ((area[0] + 30.0) / 10.0).ceil() * 10.0 + 10.0 * r.below(cells(area[0], area[2])) as f64;
    let y = ((area[1] + 30.0) / 10.0).ceil() * 10.0 + 10.0 * r.below(cells(area[1], area[3])) as f64;
    [x, y]
}

/// A wire's far end: mostly along an axis, sometimes slanted.
fn far_end(r: &mut Rng, from: P) -> P {
    let len = 10.0 * (1 + r.below(15)) as f64;
    let sign = if r.chance(50) { 1.0 } else { -1.0 };
    match r.below(10) {
        0..=4 => [from[0] + sign * len, from[1]],
        5..=8 => [from[0], from[1] + sign * len],
        _ => [from[0] + sign * len, from[1] + len],
    }
}

fn some_ids(r: &mut Rng, pool: &[ElementId]) -> Vec<ElementId> {
    (0..1 + r.below(3)).filter_map(|_| r.pick(pool)).collect()
}

/// A random operation on the sheet as it is now. Elements come from the model; now and then an id that is gone.
fn random_edit(r: &mut Rng, w: &World, m: &Sheet) -> Edit {
    let sheet = w.sheet;
    let area = m.header.page_area().expect("page area");
    let free: Vec<ElementId> = m.order.iter().copied().filter(|id| !m.is_form(*id)).collect();
    let wires: Vec<ElementId> = m.wires.iter().map(|x| x.id).collect();
    let pins: Vec<ElementId> = m.devices.iter().flat_map(|d| d.pins.iter().map(|p| p.id)).collect();
    let texts: Vec<ElementId> = m.texts.iter().map(|t| t.id).collect();
    let gone = ElementId::from_u32(m.next_id.as_u32() + 7);
    let ids = |r: &mut Rng| if r.chance(3) { vec![gone] } else { some_ids(r, &free) };
    // a device that has the text field the operation sets, else any (then the operation is refused)
    let device = |r: &mut Rng, field: Option<Field>| -> Option<Placement> {
        let fits: Vec<Placement> = m.devices.iter().filter(|d| field.as_ref().is_none_or(|f| d.text(f).is_some())).cloned().collect();
        if fits.is_empty() || r.chance(5) {
            r.pick(&m.devices)
        } else {
            r.pick(&fits)
        }
    };
    let at = spot(r, area);
    let word = |r: &mut Rng| ["Pumpe", "Ventilator", "X1", "-K9", "L1", "13", "A\nB", ""][r.below(8)].to_string();
    match r.below(100) {
        0..=9 => {
            // now and then a piece without length
            let to = if r.chance(4) { at } else { far_end(r, at) };
            Edit::AddWire { sheet, from: at, to, stroke: r.chance(10).then(|| Stroke { width: 0.5, ..Stroke::default() }) }
        }
        10..=14 => {
            // a run with a corner, ending at a point of an existing wire when there is one
            let a = at;
            let b = far_end(r, a);
            let c = r.pick(&wires).and_then(|id| m.line_ends(id)).map(|e| e.0).unwrap_or_else(|| far_end(r, b));
            Edit::AddWires { sheet, pieces: vec![(a, b), (b, c)], stroke: None, junctions: r.chance(70) }
        }
        15..=18 => Edit::AddLine { sheet, from: at, to: far_end(r, at), stroke: Stroke { width: if r.chance(85) { 0.5 } else { 1.0 }, ..Stroke::default() } },
        19..=21 => {
            // on a wire when there is one, else anywhere
            let on = r.pick(&wires).and_then(|id| m.line_ends(id)).map(|(a, b)| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]).unwrap_or(at);
            Edit::AddJunction { sheet, at: on }
        }
        22..=24 => Edit::AddText { sheet, at, text: word(r), size: [2.5, 3.5, 7.0][r.below(3)] },
        25..=31 => {
            let (name, file) = r.pick(&w.files).unwrap();
            let symbol = if r.chance(50) { Symbol::Named(name) } else { Symbol::Defined(Arc::new(definition(&file, Some("Elektrotechnik")))) };
            let symbol = if r.chance(3) { Symbol::Named("GIBTSNICHT".into()) } else { symbol };
            Edit::Place { sheet, symbol, at, tag: r.chance(40).then(|| format!("-9{}K{}", r.below(10), r.below(100))) }
        }
        32..=45 => {
            let by = [10.0 * (r.below(9) as f64 - 4.0), 10.0 * (r.below(9) as f64 - 4.0)];
            let ids = if r.chance(50) { device(r, None).map(|d| vec![d.symbol]).unwrap_or_default() } else { ids(r) };
            Edit::Move { sheet, ids, by, wires: if r.chance(60) { Wires::Follow } else { Wires::Stay } }
        }
        46..=50 => {
            let (a, b) = (at, [at[0] + 10.0 * (1 + r.below(8)) as f64, at[1] + 10.0 * (1 + r.below(5)) as f64]);
            let figure = match r.below(6) {
                0 => Figure::Rect { a, b },
                1 => Figure::RoundRect { a, b },
                2 => Figure::Oval { a, b },
                3 => Figure::Arc { from: a, to: b },
                4 => Figure::Polygon(vec![a, [b[0], a[1]], b, a]),
                _ => Figure::Arrow { from: a, to: b },
            };
            let fill = [Fill::None, Fill::Paper, Fill::Color(Rgb(0, 100, 200))][r.below(3)];
            Edit::AddShape { sheet, figure, stroke: Stroke { width: 0.5, ..Stroke::default() }, fill }
        }
        51..=57 => Edit::Turn { sheet, ids: ids(r), turn: [Turn::Left, Turn::Half, Turn::Right, Turn::MirrorX, Turn::MirrorY][r.below(5)] },
        58..=63 => {
            let look = match r.below(10) {
                0 => Look::LineWidth([0.5, 1.0, 2.0][r.below(3)]),
                1 => Look::LineColor(Rgb(200, 0, 0)),
                2 => Look::Dash(vec![4.0, 2.0]),
                3 => Look::Fill(Fill::Paper),
                4 => Look::TextSize(5.0),
                5 => Look::TextColor(Rgb(0, 0, 200)),
                6 => Look::Font("Arial".into()),
                7 => Look::Bold(r.chance(50)),
                8 => Look::Italic(r.chance(50)),
                _ => Look::Align([Align::Left, Align::Center, Align::Right][r.below(3)]),
            };
            Edit::Restyle { sheet, ids: ids(r), look }
        }
        64..=69 => Edit::Order { sheet, ids: ids(r), front: r.chance(50) },
        70..=76 => Edit::Delete { sheet, ids: ids(r) },
        77..=80 => Edit::SetTag { sheet, device: device(r, Some(Field::Tag)).map(|d| d.symbol).unwrap_or(gone), tag: format!("-9{}Q{}", r.below(10), r.below(100)) },
        81..=84 => Edit::SetArticle { sheet, device: device(r, Some(Field::Type)).map(|d| d.id).unwrap_or(gone), article: word(r) },
        85..=88 => Edit::SetPinName { sheet, pin: if r.chance(10) { r.pick(&free).unwrap_or(gone) } else { r.pick(&pins).unwrap_or(gone) }, name: word(r) },
        89..=94 => {
            let d = device(r, None);
            let fields: Vec<Field> = d.iter().flat_map(|d| d.texts.iter().map(|t| t.field.clone())).filter(|f| !matches!(f, Field::Tag | Field::Type | Field::Pin)).collect();
            let field = r.pick(&fields).unwrap_or(Field::Desc);
            Edit::SetDeviceText { sheet, device: d.map(|d| d.id).unwrap_or(gone), field, text: word(r) }
        }
        _ if texts.is_empty() => Edit::AddText { sheet, at, text: word(r), size: 3.5 },
        _ => Edit::SetFreeText { sheet, text: if r.chance(10) { r.pick(&free).unwrap_or(gone) } else { r.pick(&texts).unwrap_or(gone) }, to: word(r) },
    }
}

/// Per kind of operation: how many ran, how many were refused.
type Stats = HashMap<String, (usize, usize)>;

/// Runs `steps` random operations on one sheet; the first broken invariant comes back with seed, step and operation.
fn run(seed: u64, page: i64, steps: usize) -> Result<Stats, String> {
    let (mut s, w, _p) = open(&format!("{seed}-{page}"), page);
    let mut r = Rng::new(seed);
    invariants(&s, page).map_err(|e| format!("seed {seed}: the sample sheet {page} itself breaks an invariant: {e}"))?;
    let mut stats = Stats::new();
    for step in 0..steps {
        let m = s.model(page).unwrap();
        let edit = random_edit(&mut r, &w, &m);
        let before = (s.doc(page).unwrap().to_bytes(), m.clone());
        let fail = |what: String| format!("seed {seed}, step {step}, sheet {page}: {what}\n  operation: {}", describe(&edit));
        let kind = describe(&edit).split([' ', '{']).next().unwrap_or_default().to_string();
        match s.apply(&edit) {
            Ok(done) => {
                stats.entry(kind).or_default().0 += 1;
                let now = s.model(page).unwrap();
                if let Some(id) = done.new.iter().find(|id| !now.has(**id) || **id < m.next_id) {
                    return Err(fail(format!("reports {id} as new, but it is not a new element of the sheet")));
                }
                invariants(&s, page).map_err(|e| fail(format!("invariant broken: {e}")))?;
            }
            Err(e) => {
                stats.entry(kind).or_default().1 += 1;
                if s.doc(page).unwrap().to_bytes() != before.0 || *s.model(page).unwrap() != *before.1 {
                    return Err(fail(format!("refused with «{e}» but changed the sheet")));
                }
            }
        }
    }
    Ok(stats)
}

#[test]
fn the_sample_sheets_keep_the_invariants() {
    let (mut s, _w, _p) = open("sample", 102);
    for page in [101, 102, 103, 104, 105] {
        s.ensure_loaded(page).unwrap();
        invariants(&s, page).unwrap_or_else(|e| panic!("sheet {page}: {e}"));
    }

    // the check is no empty promise: each kind of damage is found
    let good = s.model(102).unwrap();
    let first = good.order[0];
    let dev = good.devices[0].clone();
    let wire = good.wires[0].id;
    type Damage = Box<dyn Fn(&mut Sheet)>;
    let damages: Vec<(&str, Damage)> = vec![
        ("a twin id", Box::new(move |m| m.order.push(first))),
        (
            "a wrong index",
            Box::new(move |m| {
                m.index.insert(first, 99_999);
            }),
        ),
        (
            "a missing what",
            Box::new(|m| {
                m.what.pop();
            }),
        ),
        ("a low next_id", Box::new(|m| m.next_id = ElementId::from_u32(1))),
        ("a wrong place", Box::new(move |m| m.wires[0].id = first)),
        ("a lost member", Box::new(move |m| m.devices[0].members.retain(|x| *x != dev.symbol))),
        ("a wire in no net", Box::new(move |m| m.nets.iter_mut().for_each(|n| n.wires.retain(|w| *w != wire)))),
        ("a wire in two nets", Box::new(move |m| m.nets.push(kxmodel::Net { wires: vec![wire], ..Default::default() }))),
        (
            "a net out of range",
            Box::new(move |m| {
                m.net_index.insert(wire, 99_999);
            }),
        ),
        ("a conductor without its wires in the net", Box::new(|m| m.nets[m.conductors[0].net].wires.clear())),
    ];
    for (what, damage) in damages {
        let mut m = (*good).clone();
        damage(&mut m);
        assert!(model_invariants(&m).is_err(), "not found: {what}");
    }
}

#[test]
fn a_refused_operation_leaves_the_sheet_as_it_was() {
    let (mut s, w, _p) = open("refused", 102);
    let m = s.model(102).unwrap();
    let before = (s.doc(102).unwrap().to_bytes(), m.clone());
    let gone = ElementId::from_u32(m.next_id.as_u32() + 5);
    let thin = Some(Stroke { width: 0.5, ..Stroke::default() });
    let sheet = w.sheet;
    let refused = [
        Edit::AddWire { sheet, from: [100.0, 100.0], to: [200.0, 100.0], stroke: thin },
        Edit::AddLine { sheet, from: [100.0, 100.0], to: [200.0, 100.0], stroke: Stroke::default() },
        Edit::Place { sheet, symbol: Symbol::Named("GIBTSNICHT".into()), at: [100.0, 100.0], tag: None },
        Edit::Move { sheet, ids: vec![m.devices[0].id, gone], by: [10.0, 0.0], wires: Wires::Follow },
        Edit::Turn { sheet, ids: vec![gone], turn: Turn::Left },
        Edit::Delete { sheet, ids: vec![m.devices[0].id, gone] },
        Edit::SetTag { sheet, device: gone, tag: "-K1".into() },
        Edit::SetPinName { sheet, pin: m.wires[0].id, name: "1".into() },
        Edit::SetFreeText { sheet, text: m.devices[0].id, to: "x".into() },
        Edit::AddShape { sheet, figure: Figure::Polygon(vec![[100.0, 100.0]]), stroke: Stroke::default(), fill: Fill::None },
    ];
    for e in &refused {
        assert!(s.apply(e).is_err(), "should be refused: {}", describe(e));
        assert_eq!(s.doc(102).unwrap().to_bytes(), before.0, "bytes changed by {}", describe(e));
        assert_eq!(*s.model(102).unwrap(), *before.1, "model changed by {}", describe(e));
    }
}

#[test]
fn random_operations_keep_the_invariants() {
    let stats = run(1, 102, 30).unwrap_or_else(|e| panic!("{e}"));
    println!("{stats:?}");
    let ran = stats.values().filter(|c| c.0 > 0).count();
    let refused: usize = stats.values().map(|c| c.1).sum();
    assert!(ran >= 8 && refused < 15, "the generator should mostly make valid operations of many kinds: {stats:?}");
}

#[test]
#[ignore = "tief: random operation sequences, 4 seeds on 2 sheets, 300 steps each (a few minutes)"]
fn tief_random_operations_keep_the_invariants() {
    let mut failures = Vec::new();
    for seed in 1..=4u64 {
        for page in [102, 104] {
            match run(seed * 7919, page, 300) {
                Ok(stats) => println!("seed {seed}, sheet {page}: {stats:?}"),
                Err(e) => failures.push(e),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
