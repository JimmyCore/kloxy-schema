//! Potentials and connection check.

use crate::common::*;
use kxewf::session::nets::Severity;
use kxewf::session::Session;

fn sid(n: i64) -> kxmodel::PlacementId {
    kxewf::devices::placement_id(n)
}

#[test]
fn potentials_and_check() {
    let (_base, dir) = setup("nets").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    let pot = s.potentials().unwrap();
    // the L1 interruption point on page 10 and its counterpart on page 11 share one potential
    s.ensure_loaded(10).unwrap();
    let doc = s.doc(10).unwrap();
    let id = |i: usize| kxmodel::ElementId::from_u32(doc.ids()[i]);
    let ans = id(doc.objects.iter().position(|o| o.raw_kind() == "sAns" && o.raw_int("sym") == Some(7)).unwrap());
    let p = pot.of_object(10, ans).expect("pin in a net");
    let pages = pot.pages_of(p);
    assert!(pages.contains(&10) && pages.contains(&11), "{pages:?}");
    assert!(pot.name(p).contains("L1"), "{}", pot.name(p));
    // N and L1 are different potentials
    let n_ans = id(doc.objects.iter().position(|o| o.raw_kind() == "sAns" && o.raw_int("sym") == Some(10)).unwrap());
    assert_ne!(pot.of_object(10, n_ans), Some(p));
    let f = s.check_connections().unwrap();
    for x in &f {
        println!("{:?} {} {} {:?}", x.severity, x.page, x.text, x.at);
    }
    let errors = f.iter().filter(|x| x.severity == Severity::Error).count();
    println!("{} findings, {errors} errors", f.len());
    assert_eq!(errors, 0, "EWF's own sample has no connection errors");
    assert!(f.iter().any(|x| x.text.contains("Unterbrechungsstelle L2 ohne Gegenstück") && x.page == 11));

    // a branch ending on a wire without dot is an error, with dot it is connected
    let style = kxewf::session::default_line_style();
    s.add_line(12, [600.0, 400.0], [800.0, 400.0], &style).unwrap();
    s.add_line(12, [700.0, 400.0], [700.0, 300.0], &style).unwrap();
    let f = s.check_connections().unwrap();
    // (no device on these wires: graphic lines are not checked)
    assert!(!f.iter().any(|x| x.page == 12 && x.at == Some([700.0, 400.0])));
    // connect the branch to a device connection of page 12
    let doc = s.doc(12).unwrap();
    let pin = doc.objects.iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt")).next().unwrap();
    s.add_line(12, [700.0, 300.0], [pin[0], 300.0], &style).unwrap();
    s.add_line(12, [pin[0], 300.0], [pin[0], pin[1]], &style).unwrap();
    let f = s.check_connections().unwrap();
    assert!(f.iter().any(|x| x.page == 12 && x.severity == Severity::Error && x.at == Some([700.0, 400.0])), "T without dot");
    s.add_point(12, [700.0, 400.0]).unwrap();
    let f = s.check_connections().unwrap();
    assert!(!f.iter().any(|x| x.page == 12 && x.at == Some([700.0, 400.0]) && x.severity == Severity::Error), "dot connects");
}

#[test]
fn auto_junctions() {
    let (_base, dir) = setup("netsauto").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let st = kxewf::session::default_line_style();
    let dots = |s: &Session| s.doc(12).unwrap().objects.iter().filter(|o| o.raw_kind() == "Point").count();
    let d0 = dots(&s);
    // rail, then a branch ending on its middle -> one dot
    assert_eq!(s.add_wire(12, [600.0, 400.0], [800.0, 400.0], &st).unwrap().1, 0);
    assert_eq!(s.add_wire(12, [700.0, 400.0], [700.0, 300.0], &st).unwrap().1, 1);
    // a crossing wire gets no dot
    assert_eq!(s.add_wire(12, [650.0, 450.0], [650.0, 350.0], &st).unwrap().1, 0);
    // a new rail drawn through an existing wire end -> dot at that end
    s.add_wire(12, [900.0, 500.0], [900.0, 420.0], &st).unwrap();
    assert_eq!(s.add_wire(12, [850.0, 420.0], [950.0, 420.0], &st).unwrap().1, 1);
    assert_eq!(dots(&s), d0 + 2);
    s.save().unwrap();
    verify(&dir, 0);
}

#[test]
fn switching_simulation() {
    use kxmodel::sim::{simulate, SimState};
    let (_base, dir) = setup("netssim").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    let pot = s.potentials().unwrap();
    let idle = simulate(&pot, &SimState::default());
    assert!(idle.stable);
    println!("idle energized {:?}", idle.energized);
    assert!(!idle.energized.is_empty(), "control voltage reaches something");
    // control fuse -F2 (LS 1L) off: nothing on the control side is energized any more
    let f2 = *pot.facts.iter().find(|(id, f)| f.family.as_str() == "Ger_F" && f.role == kxmodel::Role::Main && s.tag_of(**id, 12).ends_with("F2")).unwrap().0;
    let mut st = SimState::default();
    st.tripped.insert(f2);
    let off = simulate(&pot, &st);
    println!("F2 off energized {:?}", off.energized);
    assert!(off.energized.len() < idle.energized.len());
    // forcing the break contact of the external interlock in "Ansteuerung" (Sym 80) closed keeps the result stable
    let mut st = SimState { coils_on: idle.coils_on.clone(), ..Default::default() };
    st.forced.insert(sid(80));
    assert!(simulate(&pot, &st).stable);
}

#[test]
fn selector_switch() {
    use kxmodel::sim::{simulate, SimState};
    let (_base, dir) = setup("netssel").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    let pot = s.potentials().unwrap();
    // S1 "Schalter 1-0-2" (Sym 77): the two positions switch different circuits
    let mut results = Vec::new();
    for p in 0u8..3 {
        let mut st = SimState::default();
        // the interlock contact of the external control (Sym 80) is open at rest: force it closed
        st.forced.insert(sid(80));
        st.position.insert(sid(77), p);
        let r = simulate(&pot, &st);
        assert!(r.stable);
        let mut c: Vec<kxmodel::PlacementId> = r.coils_on.iter().copied().collect();
        c.sort();
        println!("position {p}: coils {c:?}");
        results.push(c);
    }
    assert_ne!(results[0], results[1], "position 1 changes something");
    assert_ne!(results[1], results[2], "positions 1 and 2 differ");
}

#[test]
fn short_between_potentials() {
    let (_base, dir) = setup("netsshort").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let st = kxewf::session::default_line_style();
    // page 12: L1 rail at y=1054, N rail at y=1034 (x 140..); bridge them
    let doc = s.doc(12).unwrap();
    let rails: Vec<[f64; 4]> = s.wire_segments(12).into_iter().filter(|r| r[1] == r[3] && (r[1] - 1054.0).abs() < 0.1 || (r[1] - 1034.0).abs() < 0.1).collect();
    let _ = doc;
    assert!(rails.len() >= 2, "{rails:?}");
    s.add_wire(12, [150.0, 1054.0], [150.0, 1034.0], &st).unwrap();
    s.add_point(12, [150.0, 1054.0]);
    s.add_point(12, [150.0, 1034.0]);
    let f = s.check_connections().unwrap();
    assert!(f.iter().any(|x| x.severity == kxewf::session::nets::Severity::Error && x.text.contains("Verschiedene Potentiale")), "{:?}", f.iter().map(|x| &x.text).collect::<Vec<_>>());
}

#[test]
fn terminal_on_wire() {
    use kxewf::library::{Library, SymbolFile};
    let (_base, dir) = setup("netsterm").expect("Testprojekt oder Bibliothek fehlt");
    let lib = Library::open(&vendor().join("MacSchema_Data/Symbols.ewl"));
    // first terminal symbol of the library that starts a strip
    let mut term: Option<SymbolFile> = None;
    'outer: for sec in &lib.sectors {
        for g in &sec.groups {
            for it in &g.items {
                if let Ok(sf) = SymbolFile::load(&lib.path_of(&sec.code, &g.code, it)) {
                    if sf.kind().trim() == "MKle_X" {
                        term = Some(sf);
                        break 'outer;
                    }
                }
            }
        }
    }
    let term = term.expect("terminal symbol");
    let pins = term.pins();
    assert!(!pins.is_empty());
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    // a long vertical wire of page 12
    let w = s.wire_segments(12).into_iter().find(|w| (w[0] - w[2]).abs() < 1e-6 && (w[1] - w[3]).abs() > 120.0).unwrap();
    let (lo, hi) = (w[1].min(w[3]), w[1].max(w[3]));
    let y = ((lo + hi) / 2.0 / 10.0).round() * 10.0;
    let last = pins.len() - 1;
    let mid = [(pins[0].1[0] + pins[last].1[0]) / 2.0, (pins[0].1[1] + pins[last].1[1]) / 2.0];
    let r = s.place_symbol(12, &term, [w[0] - mid[0], y - mid[1]], None).expect("placed");
    assert!(!r.is_empty());
    // the terminal's connection lies on the wire: same potential as the wire
    let pot = s.potentials().unwrap();
    let doc = s.doc(12).unwrap();
    let ans = r.iter().copied().find(|i| doc.obj(*i).is_some_and(|o| o.raw_kind() == "sAns")).expect("connection");
    let wire = doc.objects.iter().position(|o| o.raw_kind() == "Line" && o.raw_nums("line").map(|v| v[0] == w[0] && v[1].min(v[3]) <= y && v[1].max(v[3]) >= y).unwrap_or(false)).expect("wire");
    let wire = kxmodel::ElementId::from_u32(doc.ids()[wire]);
    assert_eq!(pot.of_object(12, ans), pot.of_object(12, wire));
    // the terminal is connected on both sides
    let f = s.check_connections().unwrap();
    assert!(!f.iter().any(|x| x.page == 12 && x.text.contains("nicht angeschlossen") && x.objs.iter().any(|o| r.contains(o))), "{:?}", f);
    s.save().unwrap();
    verify(&dir, 0);
}

#[test]
fn time_relay_off_delay() {
    use kxmodel::sim::{simulate, Phase, SimState};
    let (_base, dir) = setup("netstimer").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    let pot = s.potentials().unwrap();
    // K13 (Sym 115, "Relais Ausschaltv."): coil fed through the make contact of K11 (103) and a break contact (105)
    let mut st = SimState::default();
    let r0 = simulate(&pot, &st);
    assert!(!r0.coils_on.contains(&sid(115)));
    assert_eq!(r0.timers.get(&sid(115)), Some(&Phase::Idle));
    st.forced.insert(sid(103)); // make contact of K11 closed; the break contact 105 stays closed at rest
    st.coils_on = r0.coils_on.clone();
    st.timers = r0.timers.clone();
    let r1 = simulate(&pot, &st);
    assert!(r1.coils_on.contains(&sid(115)), "coil energized");
    assert_eq!(r1.timers.get(&sid(115)), Some(&Phase::Active), "off-delay: contacts switch at once");
    // power off: contacts stay for the delay
    let mut st2 = SimState { coils_on: r1.coils_on.clone(), timers: r1.timers.clone(), ..Default::default() };
    let r2 = simulate(&pot, &st2);
    assert!(!r2.coils_on.contains(&sid(115)));
    assert_eq!(r2.timers.get(&sid(115)), Some(&Phase::Releasing), "contacts still switched while the time runs");
    // the contact (Sym 107, 15-16 of the changeover) is still in the switched position
    let closed_107 = |r: &kxmodel::sim::SimResult| r.closed.iter().filter(|c| c.0 == sid(107)).map(|c| format!("{}-{}", c.1, c.2)).collect::<Vec<_>>();
    assert_eq!(closed_107(&r2), closed_107(&r1), "same contact state during Releasing");
    // time is up
    st2.timers = r2.timers.iter().map(|(k, v)| (*k, v.elapsed())).collect();
    st2.coils_on = r2.coils_on.clone();
    let r3 = simulate(&pot, &st2);
    assert_eq!(r3.timers.get(&sid(115)), Some(&Phase::Idle));
    assert_ne!(closed_107(&r3), closed_107(&r1), "contacts fell back");
}

/// The plan of the wire preview (`plan_wires`) is exactly what `add_wire` does afterwards: the same junctions, and
/// the crossings are places where two wires touch without being connected.
#[test]
fn plan_wires_equals_add_wire() {
    let (_base, dir) = setup("netsplan").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let st = kxewf::session::default_line_style();
    // a small grid of wires in a free area, then random routes over it
    let (x0, y0) = (6000.0, 6000.0);
    for k in 0..4 {
        let o = k as f64 * 40.0;
        s.add_wire(12, [x0, y0 + o], [x0 + 160.0, y0 + o], &st).unwrap();
        s.add_wire(12, [x0 + o, y0 - 20.0], [x0 + o, y0 + 140.0], &st).unwrap();
    }
    let mut rng = 0x2545F4914F6CDD1Du64;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        ((rng >> 11) % 17) as f64
    };
    let (mut with_dots, mut with_cross) = (0, 0);
    for round in 0..120 {
        let mut path: Vec<[f64; 4]> = Vec::new();
        let mut a = [x0 + next() * 10.0, y0 + next() * 10.0 - 10.0];
        for _ in 0..(1 + round % 3) {
            let b = if next() < 8.0 { [x0 + next() * 10.0, a[1]] } else { [a[0], y0 + next() * 10.0 - 10.0] };
            if (a[0] - b[0]).abs() + (a[1] - b[1]).abs() > 1.0 {
                path.push([a[0], a[1], b[0], b[1]]);
            }
            a = b;
        }
        let plan = s.plan_wires(12, &path, true);
        let n0 = s.doc(12).unwrap().objects.len();
        let dots0: Vec<[f64; 2]> = s.doc(12).unwrap().objects.iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt")).map(|v| [v[0], v[1]]).collect();
        for seg in &path {
            s.add_wire(12, [seg[0], seg[1]], [seg[2], seg[3]], &st).unwrap();
        }
        let doc = s.doc(12).unwrap();
        let added: Vec<[f64; 2]> = doc.objects[n0..].iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt")).map(|v| [v[0], v[1]]).collect();
        let mut want = plan.dots.clone();
        want.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut got = added.clone();
        got.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(got, want, "Runde {round}: Weg {path:?}, schon vorhandene Punkte {}", dots0.len());
        if !want.is_empty() {
            with_dots += 1;
        }
        // crossings: no dot after drawing, the wires are not connected
        let g = kxewf::session::nets::page_graph(doc);
        for c in &plan.crossings {
            assert!(
                !doc.objects.iter().any(|o| o.raw_kind() == "Point" && o.raw_nums("pt").is_some_and(|v| (v[0] - c[0]).abs() < 0.05 && (v[1] - c[1]).abs() < 0.05)),
                "Kreuzung {c:?} hat einen Punkt, Weg {path:?}, neue Punkte {added:?}, Plan {plan:?}"
            );
            with_cross += 1;
        }
        let _ = g;
        // back to the initial state: remove the new objects
        let doc = s.doc_mut(12).unwrap();
        doc.objects.truncate(n0);
    }
    assert!(with_dots > 5 && with_cross > 5, "zu wenige Fälle: Punkte {with_dots}, Kreuzungen {with_cross}");
}
