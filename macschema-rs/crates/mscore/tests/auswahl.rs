//! Die Auswahl: Klick und Ziehen treffen ein Gerät auch im Inneren seines Symbols; die Auswahl hält feste Kennungen
//! (Etappe E2.2): Wird davor etwas gelöscht, bleibt dasselbe Gerät gewählt, nur seine Plätze in der Zeichenreihenfolge
//! rücken nach. Am Beispielprojekt Mehrzweckhalle Nord.

use mscore::{exec, InputEv, Workspace};
use msformat::draw::Prim;

fn mehrzweckhalle(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("auswahl-{tag}"));
    let w = Workspace::open(p.path());
    assert!(w.is_open(), "{:?}", w.error);
    (w, p)
}

fn ev(kind: &str, page: i64, p: [f64; 2]) -> InputEv {
    InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Abstand zum Strich eines Pfads (ohne Inneres), wie ihn der Treffer früher allein kannte.
fn stroke_dist(pts: &[[f64; 2]], p: [f64; 2]) -> f64 {
    let seg = |a: [f64; 2], b: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        let t = if l2 <= 1e-12 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) };
        ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
    };
    let n = pts.len();
    (0..n).map(|i| seg(pts[i], pts[(i + 1) % n])).fold(f64::MAX, f64::min)
}

/// Ein Punkt im Inneren einer kleinen geschlossenen Form eines Geräts (Spule, Kästchen, Motorkreis), der weiter als die
/// Toleranz von jedem Strich und Text liegt: dort traf ein Klick früher nichts.
fn inside_point(w: &mut Workspace, page: i64) -> Option<(kxmodel::Placement, [f64; 2])> {
    let m = w.session.as_ref().unwrap().model(page)?;
    let items = w.page_items(page);
    for d in &m.devices {
        for it in items.iter().filter(|it| it.obj.is_some_and(|o| d.members.contains(&o))) {
            let Prim::Path { pts, closed, fill: None, .. } = &it.prim else { continue };
            let ring = *closed || (pts.len() > 3 && pts.first() == pts.last());
            let b = msproject::geom::prim_bbox(&it.prim);
            let (wd, ht) = (b[2] - b[0], b[3] - b[1]);
            if !ring || pts.len() < 3 || wd.min(ht) < 10.0 || wd.max(ht) > 60.0 {
                continue;
            }
            let free = |c: [f64; 2]| stroke_dist(pts, c) > 4.0 && !items.iter().filter(|o| !std::ptr::eq(*o, it) && o.obj.is_some()).any(|o| mscore::geometry::prim_dist(&o.prim, c) <= 4.0);
            let grid = (1..10).flat_map(|i| (1..10).map(move |j| [b[0] + wd * i as f64 / 10.0, b[1] + ht * j as f64 / 10.0]));
            if let Some(c) = grid.into_iter().find(|c| free(*c)) {
                return Some((d.clone(), c));
            }
        }
    }
    None
}

#[test]
fn a_device_is_grabbed_inside_its_symbol_and_dragged() {
    let (mut w, _p) = mehrzweckhalle("innen");
    let found = [102, 103, 104, 105].into_iter().find_map(|page| {
        w.session.as_mut().unwrap().ensure_loaded(page).ok()?;
        inside_point(&mut w, page).map(|(d, c)| (page, d, c))
    });
    let (page, dev, c) = found.expect("ein Gerät mit kleiner geschlossener Form (Spule, Kästchen) auf den Blättern 102–105");
    assert!(exec(&mut w, "tool.select").ok);
    w.input(ev("down", page, c));
    assert!(w.sel_ids().iter().any(|i| dev.members.contains(i)), "der Klick ins Innere wählt {}", dev.tag());
    w.input(ev("move", page, [c[0] + 20.0, c[1]]));
    w.input(ev("move", page, [c[0] + 40.0, c[1]]));
    let out = w.input(ev("up", page, [c[0] + 40.0, c[1]]));
    assert!(out.committed.is_some(), "Ziehen ergibt einen Schritt");
    let m = w.session.as_ref().unwrap().model(page).unwrap();
    let moved = m.devices.iter().find(|d| d.id == dev.id).map(|d| d.at[0] - dev.at[0]);
    assert_eq!(moved, Some(40.0), "{} 40 nach rechts", dev.tag());
}

#[test]
fn only_small_closed_shapes_hit_inside() {
    let ring = |s: f64| Prim::Path { pts: vec![[0.0, 0.0], [s, 0.0], [s, s / 2.0], [0.0, s / 2.0]], closed: true, stroke: None, fill: None };
    assert_eq!(mscore::geometry::prim_dist(&ring(30.0), [15.0, 7.5]), 0.0, "Spule: das Innere trifft");
    // ein Kasten um andere Geräte: im Inneren beginnt der Aufziehrahmen
    assert!(mscore::geometry::prim_dist(&ring(200.0), [100.0, 50.0]) > 40.0);
    // offen gezeichnet, aber mit gleichem Anfang und Ende: auch eine Spule
    let drawn = Prim::Path { pts: vec![[0.0, 0.0], [30.0, 0.0], [30.0, 15.0], [0.0, 15.0], [0.0, 0.0]], closed: false, stroke: None, fill: None };
    assert_eq!(mscore::geometry::prim_dist(&drawn, [15.0, 7.5]), 0.0);
}

#[test]
fn selection_stays_on_the_device_when_objects_before_it_are_deleted() {
    let (mut w, _p) = mehrzweckhalle("loeschen");
    let page = 102;
    let m = w.session.as_ref().unwrap().model(page).expect("Blatt 102");
    // ein Gerät, vor dem eine Leitung liegt
    let (dev, wire) = m
        .devices
        .iter()
        .find_map(|d| {
            let first = d.members.iter().filter_map(|id| m.pos_of(*id)).min()?;
            let wire = m.wires.iter().filter(|l| m.pos_of(l.id).is_some_and(|p| p < first)).map(|l| l.id).next()?;
            Some((d.clone(), wire))
        })
        .expect("Gerät mit einer Leitung davor");
    let mut before: Vec<usize> = dev.members.iter().filter_map(|id| m.pos_of(*id)).collect();
    before.sort_unstable();
    w.select(page, before.clone());
    let ids = w.selection.clone();
    assert_eq!(ids.len(), before.len());
    assert_eq!(w.sel(), before);

    w.session.as_mut().unwrap().delete_objects(page, &[wire]);
    w.touch(page);

    assert_eq!(w.selection, ids, "die Kennungen der Auswahl bleiben");
    let after = w.sel();
    assert_eq!(after, before.iter().map(|p| p - 1).collect::<Vec<_>>(), "die Plätze rücken um eins nach vorn");
    let m2 = w.session.as_ref().unwrap().model(page).unwrap();
    assert!(after.iter().all(|p| m2.at_pos(*p).is_some_and(|id| dev.members.contains(&id))), "dasselbe Gerät ist gewählt");
    assert!(!m2.has(wire));
}

#[test]
fn deleted_objects_drop_out_of_the_selection() {
    let (mut w, _p) = mehrzweckhalle("weg");
    let page = 102;
    let m = w.session.as_ref().unwrap().model(page).expect("Blatt 102");
    let wires: Vec<kxmodel::ElementId> = m.wires.iter().take(2).map(|l| l.id).collect();
    assert_eq!(wires.len(), 2);
    w.select_ids(page, wires.clone());
    w.session.as_mut().unwrap().delete_objects(page, &wires[..1]);
    w.touch(page);
    assert_eq!(w.sel().len(), 1, "nur die übrige Leitung bleibt gewählt");
}
