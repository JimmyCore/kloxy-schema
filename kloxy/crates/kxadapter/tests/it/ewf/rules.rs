//! Random operation sequences on an EWF project and on its kloxy copy in step: after every operation both give the same
//! answer, the same model and register, and the model keeps the invariants. What the kloxy store cannot do yet it
//! refuses before anything changes; that operation is then left out on both.

use super::parity::{both, compare, PAGE};
use kxmodel::edit::{Edit, EditError, Figure, Fill, Look, Rgb, Splice, Store, Stroke, Symbol, Turn, Wires};
use kxmodel::{Align, ElementId, Sheet, SheetId, P};
use std::collections::BTreeMap;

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

/// A random operation on the sheet as it is now; elements come from the model, now and then an id that is gone. Symbols
/// to place come from `symbols`.
fn random_edit(r: &mut Rng, sheet: SheetId, m: &Sheet, symbols: &[Symbol]) -> Edit {
    let area = m.header.page_area().expect("page area");
    let free: Vec<ElementId> = m.order.iter().copied().filter(|id| !m.is_form(*id)).collect();
    let wires: Vec<ElementId> = m.wires.iter().map(|x| x.id).collect();
    let texts: Vec<ElementId> = m.texts.iter().map(|t| t.id).collect();
    let devices: Vec<ElementId> = m.devices.iter().map(|d| d.id).collect();
    let parts: Vec<ElementId> = m.devices.iter().flat_map(|d| d.texts.iter().map(|t| t.id)).collect();
    let gone = ElementId::from_u32(m.next_id.as_u32() + 7);
    let ids = |r: &mut Rng| -> Vec<ElementId> {
        if r.chance(3) {
            return vec![gone];
        }
        let pool = if r.chance(30) { &devices } else { &free };
        (0..1 + r.below(3)).filter_map(|_| r.pick(pool)).collect()
    };
    let at = spot(r, area);
    let word = |r: &mut Rng| ["Pumpe", "X1", "-K9", "L1", "A\nB", ""][r.below(6)].to_string();
    match r.below(125) {
        0..=11 => {
            let to = if r.chance(4) { at } else { far_end(r, at) };
            Edit::AddWire { sheet, from: at, to, stroke: None }
        }
        12..=19 => {
            // a run with a corner, ending at a point of an existing wire when there is one
            let b = far_end(r, at);
            let c = r.pick(&wires).and_then(|id| m.line_ends(id)).map(|e| e.0).unwrap_or_else(|| far_end(r, b));
            Edit::AddWires { sheet, pieces: vec![(at, b), (b, c)], stroke: None, junctions: r.chance(70) }
        }
        20..=24 => Edit::AddLine { sheet, from: at, to: far_end(r, at), stroke: Stroke { width: 0.5, color: Rgb(0x80, 0x80, 0x80), dash: vec![2.0, 2.0] } },
        25..=29 => {
            let on = r.pick(&wires).and_then(|id| m.line_ends(id)).map(|(a, b)| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]).unwrap_or(at);
            Edit::AddJunction { sheet, at: on }
        }
        30..=35 => Edit::AddText { sheet, at, text: word(r), size: [2.5, 3.5, 7.0][r.below(3)] },
        36..=43 => {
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
        44..=59 => {
            let by = [10.0 * (r.below(9) as f64 - 4.0), 10.0 * (r.below(9) as f64 - 4.0)];
            Edit::Move { sheet, ids: ids(r), by, wires: if r.chance(30) { Wires::Follow } else { Wires::Stay } }
        }
        60..=69 => {
            let look = match r.below(9) {
                0 => Look::LineWidth([0.5, 1.0, 2.0][r.below(3)]),
                1 => Look::LineColor(Rgb(200, 0, 0)),
                2 => Look::Dash(vec![4.0, 2.0]),
                3 => Look::Fill(Fill::Paper),
                4 => Look::TextSize(5.0),
                5 => Look::TextColor(Rgb(0, 0, 200)),
                6 => Look::Bold(r.chance(50)),
                7 => Look::Italic(r.chance(50)),
                _ => Look::Align([Align::Left, Align::Center, Align::Right][r.below(3)]),
            };
            Edit::Restyle { sheet, ids: ids(r), look }
        }
        70..=77 => Edit::Order { sheet, ids: ids(r), front: r.chance(50) },
        78..=89 => Edit::Delete { sheet, ids: ids(r) },
        90..=99 if texts.is_empty() => Edit::AddText { sheet, at, text: word(r), size: 3.5 },
        90..=99 => Edit::SetFreeText { sheet, text: if r.chance(10) { r.pick(&free).unwrap_or(gone) } else { r.pick(&texts).unwrap_or(gone) }, to: word(r) },
        100..=105 => Edit::Turn { sheet, ids: ids(r), turn: [Turn::Left, Turn::Right, Turn::Half, Turn::MirrorX, Turn::MirrorY][r.below(5)] },
        106..=110 => {
            let by = [10.0 * (r.below(5) as f64 - 2.0), 10.0 * (r.below(5) as f64 - 2.0)];
            Edit::MoveParts { sheet, ids: r.pick(&parts).into_iter().collect(), by, wires: Wires::Stay }
        }
        111..=114 => match r.pick(&wires) {
            Some(like) => Edit::AddWiresLike { sheet, pieces: vec![(at, far_end(r, at))], like, junctions: r.chance(50) },
            None => Edit::AddWire { sheet, from: at, to: far_end(r, at), stroke: None },
        },
        _ => match r.pick(symbols) {
            // now and then on the middle of a wire, so it is cut
            Some(symbol) => {
                let on = r.pick(&wires).filter(|_| r.chance(30)).and_then(|id| m.line_ends(id)).map(|(a, b)| [((a[0] + b[0]) / 20.0).round() * 10.0, ((a[1] + b[1]) / 20.0).round() * 10.0]);
                Edit::Place { sheet, symbol, at: on.unwrap_or(at), tag: r.chance(20).then(|| word(r)), turn: vec![], splice: Splice::default() }
            }
            None => Edit::Place { sheet, symbol: Symbol::Named("GIBTSNICHT".into()), at, tag: None, turn: vec![], splice: Splice::default() },
        },
    }
}

/// Did the kloxy store refuse because it cannot do this yet (not because the operation is wrong)?
fn not_yet(e: &EditError) -> bool {
    matches!(e, EditError::Refused(t) if t.contains("kann ein kloxy-Schema noch nicht"))
}

/// Per kind of operation: done on both, refused on both, left out (the kloxy store cannot do it yet).
type Stats = BTreeMap<String, [usize; 3]>;

/// Runs `steps` random operations on both stores; the first difference or broken invariant panics with seed and step.
fn run(seed: u64, steps: usize) -> Stats {
    let (mut s, mut k, sheet, _p) = both(&format!("rules-{seed}"));
    // the symbols of the project, and a coil with its contacts from the library
    super::placing::with_libraries(&mut s, &mut k);
    let mut symbols: Vec<Symbol> = super::placing::symbols(&s, &k).into_iter().map(|(d, _)| Symbol::Defined(d)).collect();
    symbols.extend(["ETK003", "ET1002", "ET1007"].map(|n| Symbol::Named(n.into())));
    let mut r = Rng::new(seed);
    let mut stats = Stats::new();
    for step in 0..steps {
        let m = Store::sheet(&k, sheet).unwrap();
        let edit = random_edit(&mut r, sheet, &m, &symbols);
        let kind = format!("{edit:?}").split([' ', '{']).next().unwrap_or_default().to_string();
        let what = format!("seed {seed}, step {step}: {edit:?}");
        let b = k.apply(&edit);
        if let Err(e) = &b {
            if not_yet(e) {
                assert!(*Store::sheet(&k, sheet).unwrap() == *m, "{what}: refused but changed the sheet");
                stats.entry(kind).or_default()[2] += 1;
                continue;
            }
        }
        let a = s.apply(&edit);
        assert_eq!(a, b, "{what}: answers differ");
        stats.entry(kind).or_default()[if a.is_ok() { 0 } else { 1 }] += 1;
        compare(&s, &k, sheet, &what);
        kxmodel::invariants::check(&Store::sheet(&k, sheet).unwrap()).unwrap_or_else(|e| panic!("{what}: invariant broken: {e}"));
    }
    stats
}

#[test]
fn a_look_that_would_turn_a_wire_into_a_line_or_back_is_refused_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("wire-look");
    let m = Store::sheet(&k, sheet).unwrap();
    let (wire, line) = (m.wires[0].id, m.shapes.iter().find(|x| x.kind == kxmodel::ShapeKind::Line).map(|x| x.id));
    for (id, look) in [(Some(wire), Look::LineWidth(0.5)), (Some(wire), Look::Dash(vec![5.0, 3.0])), (line, Look::LineWidth(2.0))] {
        let Some(id) = id else { continue };
        let edit = Edit::Restyle { sheet, ids: vec![id], look };
        let (a, b) = (s.apply(&edit), k.apply(&edit));
        assert!(matches!(&a, Err(EditError::Refused(t)) if t.contains("Leitung")), "{edit:?}: {a:?}");
        assert_eq!(a, b);
    }
    // a look that keeps it a wire is fine
    let edit = Edit::Restyle { sheet, ids: vec![wire], look: Look::LineWidth(2.0) };
    assert_eq!(s.apply(&edit), k.apply(&edit));
    compare(&s, &k, sheet, "a thicker wire");
}

#[test]
fn a_wire_drawn_like_a_line_or_a_line_drawn_like_a_wire_is_refused_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("wire-draw");
    let m = Store::sheet(&k, sheet).unwrap();
    let at = spot(&mut Rng::new(3), m.header.page_area().expect("page area"));
    let to = [at[0] + 50.0, at[1]];
    let thin = Stroke { width: 0.5, ..Stroke::default() };
    let line = m.shapes.iter().find(|x| x.kind == kxmodel::ShapeKind::Line).map(|x| x.id);
    let mut edits = vec![
        Edit::AddWire { sheet, from: at, to, stroke: Some(thin) },
        Edit::AddWires { sheet, pieces: vec![(at, to)], stroke: Some(Stroke { dash: vec![5.0, 3.0], ..Stroke::default() }), junctions: false },
        Edit::AddLine { sheet, from: at, to, stroke: Stroke::default() },
    ];
    edits.extend(line.map(|like| Edit::AddWiresLike { sheet, pieces: vec![(at, to)], like, junctions: false }));
    for edit in edits {
        let (a, b) = (s.apply(&edit), k.apply(&edit));
        assert!(matches!(&a, Err(EditError::Refused(t)) if t.contains("Leitung")), "{edit:?}: {a:?}");
        assert_eq!(a, b, "{edit:?}");
    }
    compare(&s, &k, sheet, "nothing drawn");
}

#[test]
fn random_operations_give_the_same_model_on_both_stores() {
    let stats = run(1, 40);
    println!("sheet {PAGE}: {stats:?}");
    let done = stats.values().filter(|c| c[0] > 0).count();
    assert!(done >= 6, "the generator should mostly make operations both stores do: {stats:?}");
}

#[test]
#[ignore = "tief: random operation sequences on both stores, 4 seeds, 250 steps each (a few minutes)"]
fn tief_random_operations_give_the_same_model_on_both_stores() {
    for seed in 1..=4u64 {
        println!("seed {seed}: {:?}", run(seed * 7919, 250));
    }
}
