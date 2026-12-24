//! Editing wires at their grips: ends, bends, middles, junction dots.

use super::hilfe::*;

/// Drag a wire end and attach it to a vertical wire: `attach` rounds without the origin of the sheet (y to …0 instead of …4).
#[test]
fn wire_end_drag_attaches_off_the_page_grid() {
    let (mut w, _p) = open("b7");
    let x = 6000.0;
    put_line(&mut w, [x, 6004.0], [x, 6204.0]);
    let i = put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    assert!(on_page_grid([5900.0, 6104.0]));
    // select the wire, then drag at the free end
    w.input(ev("down", 5850.0, 6104.0));
    w.input(ev("up", 5850.0, 6104.0));
    w.input(ev("down", 5900.0, 6104.0));
    w.input(ev("move", 5950.0, 6104.0));
    w.input(ev("move", x - 1.0, 6104.4));
    let out = w.input(ev("up", x - 1.0, 6104.4));
    assert!(out.committed.is_some());
    let ends: Vec<P> = lines(&w).iter().filter(|(j, _)| *j != i - 1).flat_map(|(_, l)| [[l[0], l[1]], [l[2], l[3]]]).filter(|p| (p[0] - x).abs() < 0.01).collect();
    eprintln!("Enden an der senkrechten Leitung: {ends:?}");
    assert!(ends.iter().all(|p| on_page_grid(*p)), "Ende neben dem Raster des Blatts: {ends:?}");
}

/// A double click on a vertical wire inserts a bend off the grid of the sheet.
#[test]
fn insert_bend_off_the_page_grid() {
    let (mut w, _p) = open("b8");
    // vertical wire on the grid of the sheet (origin 40, 94), double click between two grid rows
    let x = 6000.0;
    put_line(&mut w, [x, 6004.0], [x, 6404.0]);
    let ls0 = lines(&w);
    w.input(ev("double", x, 6191.0));
    let ls1 = lines(&w);
    let new_ends: Vec<P> = ls1.iter().filter(|l| !ls0.contains(l)).flat_map(|(_, l)| [[l[0], l[1]], [l[2], l[3]]]).collect();
    eprintln!("neue Enden {new_ends:?}");
    assert!(!new_ends.is_empty(), "kein Knick eingefügt");
    assert!(new_ends.iter().all(|p| on_page_grid(*p)), "Knick neben dem Raster: {new_ends:?}");
}

/// Move the end of a wire one grid row sideways (zoom 100 %: tol 5): the end sticks to its own wire.
#[test]
fn wire_end_sticks_to_its_own_wire() {
    let (mut w, _p) = open("b9");
    let i = put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    let t = 5.0;
    w.input(ev_tol("down", 5850.0, 6104.0, t));
    w.input(ev_tol("up", 5850.0, 6104.0, t));
    assert!(w.sel().contains(&i));
    w.input(ev_tol("down", 5900.0, 6104.0, t));
    w.input(ev_tol("move", 5900.0, 6110.0, t));
    let mv = w.input(ev_tol("move", 5900.0, 6114.0, t));
    eprintln!("Fang {:?} Vorschau {:?}", mv.snap, mv.drag.as_ref().map(|d| (&d.change, &d.add)));
    let out = w.input(ev_tol("up", 5900.0, 6114.0, t));
    let ends: Vec<P> = lines(&w).iter().flat_map(|(_, l)| [[l[0], l[1]], [l[2], l[3]]]).filter(|p| (p[0] - 5900.0).abs() < 0.01).collect();
    eprintln!("committed {:?} Enden bei x=5900: {ends:?}", out.committed);
    assert!(ends.iter().any(|p| (p[1] - 6114.0).abs() < 0.01), "Ende liess sich nicht eine Rasterzeile nach oben ziehen: {ends:?}");
}

/// Drag a wire end onto a free device pin beside which another wire passes: the wire magnet (`attach`, 3·tol) wins over
/// the pin.
#[test]
fn wire_end_drag_prefers_a_passing_wire_over_a_pin() {
    let (mut w, _p) = open("b10");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let pins = pins_in(&w, &w.sel());
    exec(&mut w, "tool.select");
    let top = *pins.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    // a foreign vertical wire 6 pt beside the pin, a free horizontal wire whose end we drag to the pin
    put_line(&mut w, [top[0] + 6.0, top[1] - 200.0], [top[0] + 6.0, top[1] + 200.0]);
    let i = put_line(&mut w, [top[0] - 200.0, top[1] + 50.0], [top[0] - 100.0, top[1] + 50.0]);
    w.input(ev("down", top[0] - 150.0, top[1] + 50.0));
    w.input(ev("up", top[0] - 150.0, top[1] + 50.0));
    assert!(w.sel().contains(&i));
    w.input(ev("down", top[0] - 100.0, top[1] + 50.0));
    w.input(ev("move", top[0] - 50.0, top[1] + 20.0));
    let mv = w.input(ev("move", top[0] + 0.5, top[1] + 0.5));
    eprintln!("Fang {:?}, Anschluss {top:?}", mv.snap);
    w.input(ev("up", top[0] + 0.5, top[1] + 0.5));
    let on_pin = lines(&w).iter().any(|(_, l)| near([l[0], l[1]], top, 0.01) || near([l[2], l[3]], top, 0.01));
    assert!(on_pin, "das gezogene Ende landet nicht auf dem Anschluss, sondern bei {:?}", mv.snap);
}

/// A click with a small jitter (1 px) on the free end of a selected wire creates no undo step and does not change the
/// wire.
#[test]
fn jitter_click_on_a_wire_handle_changes_nothing() {
    let (mut w, _p) = open("b11");
    let i = put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    w.input(ev("down", 5850.0, 6104.0));
    w.input(ev("up", 5850.0, 6104.0));
    assert!(w.sel().contains(&i));
    let before = bytes(&mut w);
    // in the middle (grip "middle") and at the end (grip "end"): 1 pt of jitter each
    for p in [[5850.0, 6104.0], [5900.0, 6104.0]] {
        w.input(ev("down", p[0] + 0.3, p[1] + 0.2));
        w.input(ev("move", p[0] + 1.3, p[1] + 1.2));
        let out = w.input(ev("up", p[0] + 1.3, p[1] + 1.2));
        eprintln!("bei {p:?}: committed {:?}", out.committed);
    }
    assert_eq!(bytes(&mut w), before, "ein Klick mit Zittern hat die Leitung verändert");
}

/// Drag a wire piece sideways at its middle (select tool), systematically over the wires of the sheet: no slanted pieces,
/// no lost pin connections, undo restores.
#[test]
#[ignore = "tief: alle Leitungen von Blatt 12"]
fn tief_drag_wire_middle() {
    let (mut w, _p) = open("b19");
    let slanted = |w: &Workspace| lines(w).iter().filter(|(_, l)| (l[0] - l[2]).abs() > 0.01 && (l[1] - l[3]).abs() > 0.01).count();
    let linked = |w: &Workspace| {
        let ps = all_pins(w);
        pin_links(w, &ps).iter().filter(|b| **b).count()
    };
    let (s0, k0) = (slanted(&w), linked(&w));
    let mut fails = Vec::new();
    let mut checked = 0;
    let mut refused = 0;
    let history = |w: &Workspace| (w.doc.can_undo(), w.doc.can_redo(), w.doc.is_dirty());
    let cands: Vec<[f64; 4]> = lines(&w).into_iter().map(|(_, l)| l).filter(|l| ((l[2] - l[0]).powi(2) + (l[3] - l[1]).powi(2)).sqrt() > 60.0).collect();
    for l in cands.iter().step_by(3).take(40) {
        let m = [(l[0] + l[2]) / 2.0, (l[1] + l[3]) / 2.0];
        let vertical = (l[0] - l[2]).abs() < 0.01;
        let d = if vertical { [20.0, 0.0] } else { [0.0, 20.0] };
        let before = bytes(&mut w);
        let state = history(&w);
        let original = w.doc.model(PAGE).unwrap();
        w.input(ev("down", m[0], m[1]));
        w.input(ev("up", m[0], m[1]));
        if w.view.selection().is_empty() || !w.sel().iter().all(|i| kind(&w, *i) == "Line") {
            w.input(ev("down", -3000.0, -3000.0));
            w.input(ev("up", -3000.0, -3000.0));
            continue;
        }
        w.input(ev("down", m[0], m[1]));
        w.input(ev("move", m[0] + d[0] / 2.0, m[1] + d[1] / 2.0));
        let mv = w.input(ev("move", m[0] + d[0], m[1] + d[1]));
        let out = w.input(ev("up", m[0] + d[0], m[1] + d[1]));
        if out.committed.is_none() {
            assert!(mv.drag.is_some() && out.message.contains("die zu einem anderen Netz gehört"), "wire {l:?}: {}", out.message);
            assert_eq!(w.doc.model(PAGE).unwrap(), original);
            assert_eq!(bytes(&mut w), before);
            assert_eq!(history(&w), state);
            refused += 1;
            w.input(ev("down", -3000.0, -3000.0));
            w.input(ev("up", -3000.0, -3000.0));
            continue;
        }
        checked += 1;
        let (s1, k1) = (slanted(&w), linked(&w));
        if s1 != s0 || k1 < k0 {
            fails.push(format!("Leitung {l:?} d {d:?}: schräg {s0}->{s1}, verbundene Anschlüsse {k0}->{k1}"));
        }
        w.undo();
        if bytes(&mut w) != before {
            fails.push(format!("Leitung {l:?}: Rückgängig stellt nicht her"));
        }
        w.input(ev("down", -3000.0, -3000.0));
        w.input(ev("up", -3000.0, -3000.0));
    }
    assert!(checked >= 2 && refused >= 4, "moved {checked}, protected {refused}");
    eprintln!("geprüft {checked}, Abweichungen {}", fails.len());
    for f in fails.iter().take(20) {
        eprintln!("  {f}");
    }
    assert!(fails.is_empty());
}

/// Crossing with a dot: click exactly on the dot and drag
#[test]
fn drag_on_junction_dot() {
    let (mut w, _p) = open("p6");
    exec(&mut w, "tool.line");
    // a horizontal wire, then a vertical one that starts in its middle (the dot appears)
    let y = 6004.0;
    w.input(ev("down", 6000.0, y));
    w.input(ev("move", 6200.0, y));
    w.input(ev("down", 6200.0, y));
    w.input(ev("cancel", 0.0, 0.0));
    exec(&mut w, "tool.line");
    w.input(ev("down", 6100.0, y));
    w.input(ev("move", 6100.0, y + 100.0));
    w.input(ev("down", 6100.0, y + 100.0));
    w.input(ev("cancel", 0.0, 0.0));
    exec(&mut w, "tool.select");
    let model = |w: &Workspace| w.doc.model(PAGE).unwrap();
    let dots = |w: &Workspace| -> Vec<P> { model(w).junctions.iter().map(|j| j.at).filter(|p| p[0] > 5990.0).collect() };
    eprintln!("P6 Punkte {:?}", dots(&w));
    let hv = w.input(ev("move", 6100.0, y)).hover;
    let m = model(&w);
    let on_wires = hv.iter().all(|i| m.wires.iter().any(|l| l.id == *i));
    w.input(ev("down", 6100.0, y));
    w.input(ev("move", 6130.0, y + 30.0));
    w.input(ev("up", 6130.0, y + 30.0));
    assert!(on_wires, "on the branch dot the hover shows the wire: {hv:?}");
    eprintln!("P6 Hover {hv:?} Punkte nachher {:?} Leitungen {:?}", dots(&w), lines(&w).into_iter().filter(|(_, l)| l[0] > 5990.0).collect::<Vec<_>>());
}

/// Drag a bend (two wires) one grid row sideways, tol 5
#[test]
fn corner_drag_one_grid_line() {
    let (mut w, _p) = open("p7");
    let t = 5.0;
    let evt = |k: &str, x: f64, y: f64| InputEv { tol: t, ..ev(k, x, y) };
    put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    put_line(&mut w, [5900.0, 6104.0], [5900.0, 6204.0]);
    w.input(evt("down", 5850.0, 6104.0));
    w.input(evt("up", 5850.0, 6104.0));
    w.input(evt("down", 5900.0, 6104.0));
    w.input(evt("move", 5905.0, 6110.0));
    let mv = w.input(evt("move", 5910.0, 6114.0));
    eprintln!("P7 Fang {:?}", mv.snap);
    w.input(evt("up", 5910.0, 6114.0));
    let ls: Vec<_> = lines(&w).into_iter().filter(|(_, l)| l[0] >= 5799.0 && l[1] > 6000.0).collect();
    eprintln!("P7 Leitungen {ls:?}");
    assert!(ls.iter().any(|(_, l)| near([l[0], l[1]], [5910.0, 6114.0], 0.01) || near([l[2], l[3]], [5910.0, 6114.0], 0.01)), "Knick klebt am alten Ort");
}

/// Pointer near the open end of an unselected wire: the end offers its grip, and dragging it adds a bend while the wire
/// stays where it was.
#[test]
fn cursor_near_end_of_unselected_wire() {
    let (mut w, _p) = open("cursor");
    exec(&mut w, "tool.select");
    put_line(&mut w, [6000.0, 6000.0], [6100.0, 6000.0]);
    put_line(&mut w, [6100.0, 6000.0], [6100.0, 6100.0]);
    w.view.clear_selection();
    let h = w.input(ev("move", 6003.0, 6000.0));
    assert_eq!((h.cursor, h.grip_hover), (Some("grip"), Some([6000.0, 6000.0])));
    w.input(ev("down", 6003.0, 6000.0));
    w.input(ev("move", 6003.0, 6040.0));
    let u = w.input(ev("up", 6003.0, 6040.0));
    assert!(u.committed.is_some(), "{}", u.message);
    let ls: Vec<[f64; 4]> = lines(&w).into_iter().map(|(_, l)| l).filter(|l| l[0] > 5900.0 && l[1] > 5900.0).collect();
    assert!(ls.contains(&[6000.0, 6000.0, 6000.0, 6044.0]), "{ls:?}");
    assert!(ls.contains(&[6100.0, 6000.0, 6000.0, 6000.0]) && ls.contains(&[6100.0, 6000.0, 6100.0, 6100.0]), "{ls:?}");
}

#[test]
fn wire_handles_select_the_run_and_drag_ends_and_segments_with_undo() {
    let (mut w, _p) = open("grips");
    // find a long vertical wire with a free end
    let (id, l) = {
        let m = w.doc.model(PAGE).unwrap();
        let fabric = kxmodel::follow::Fabric::of(&m);
        m.wires
            .iter()
            .find(|l| l.vertical() && (l.a[1] - l.b[1]).abs() > 60.0 && (fabric.end_free(l.id, 0) || fabric.end_free(l.id, 1)))
            .map(|l| (l.id, [l.a[0], l.a[1], l.b[0], l.b[1]]))
            .expect("no wire with a free end")
    };
    let mid = [l[0], (l[1] + l[3]) / 2.0];
    // a click selects the run of wires and shows handles
    w.input(ev("down", mid[0], mid[1]));
    let out = w.input(ev("up", mid[0], mid[1]));
    assert!(w.sel_ids().contains(&id), "wire not selected");
    assert!(!out.handles.is_empty(), "no handles");
    // drag the middle sideways, to a place where the wire lies on no wire of another net (the rules refuse that)
    let before = bytes(&mut w);
    let mut refused = Vec::new();
    for dx in [40.0, -40.0, 60.0, -60.0, 100.0, -100.0] {
        w.input(ev("down", mid[0], mid[1]));
        let out = w.input(ev("move", mid[0] + dx, mid[1]));
        assert!(out.drag.as_ref().map(|d| d.wire && !d.change.is_empty()).unwrap_or(false), "no preview");
        let out = w.input(ev("up", mid[0] + dx, mid[1]));
        // a refused drag changes nothing and says why
        if bytes(&mut w) != before {
            assert!(out.committed.is_some(), "the change is reported");
            break;
        }
        refused.push(out.message);
    }
    assert_ne!(bytes(&mut w), before, "{refused:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w), before, "undo does not restore");
    // a click without dragging changes nothing
    w.input(ev("down", mid[0], mid[1]));
    let out = w.input(ev("up", mid[0], mid[1]));
    assert!(out.committed.is_none());
    assert_eq!(bytes(&mut w), before);
    // a double click on the piece inserts a bend
    let n0 = count(&w);
    let out = w.input(ev("double", mid[0], mid[1]));
    assert!(out.committed.is_some() && count(&w) == n0 + 1, "no bend inserted: {}", out.message);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0);
}
