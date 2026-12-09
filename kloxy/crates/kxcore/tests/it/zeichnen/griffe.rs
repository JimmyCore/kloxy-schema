//! Editing wires at their grips: ends, bends, middles, junction dots.

use super::hilfe::*;

/// Leitungsende ziehen und an eine senkrechte Leitung anlegen: `attach` rundet ohne Nullpunkt des Blatts (y auf …0 statt …4).
#[test]
fn wire_end_drag_attaches_off_the_page_grid() {
    let (mut w, _p) = open("b7");
    let x = 6000.0;
    put_line(&mut w, [x, 6004.0], [x, 6204.0]);
    let i = put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    assert!(on_page_grid([5900.0, 6104.0]));
    // Leitung wählen, dann am freien Ende ziehen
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

/// Doppelklick auf eine senkrechte Leitung fügt einen Knick neben dem Raster des Blatts ein.
#[test]
fn insert_bend_off_the_page_grid() {
    let (mut w, _p) = open("b8");
    // senkrechte Leitung auf dem Raster des Blatts (Nullpunkt 40, 94), Doppelklick zwischen zwei Rasterzeilen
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

/// Ende einer Leitung um eine Rasterzeile quer verschieben (Zoom 100 %: tol 5): das Ende klebt an der eigenen Leitung.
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

/// Leitungsende auf einen freien Geräteanschluss ziehen, neben dem eine andere Leitung vorbeiläuft: der Leitungs-Magnet
/// (`attach`, 3·tol) geht vor dem Anschluss.
#[test]
fn wire_end_drag_prefers_a_passing_wire_over_a_pin() {
    let (mut w, _p) = open("b10");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let pins = pins_in(&w, &w.sel());
    exec(&mut w, "tool.select");
    let top = *pins.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    // eine fremde senkrechte Leitung 6 pt neben dem Anschluss, eine freie waagrechte Leitung, deren Ende wir zum Anschluss ziehen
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

/// ein Klick mit kleinem Zittern (1 px) auf das freie Ende einer gewählten Leitung legt einen Rückgängig-Schritt an
/// oder verändert die Leitung.
#[test]
fn jitter_click_on_a_wire_handle_changes_nothing() {
    let (mut w, _p) = open("b11");
    let i = put_line(&mut w, [5800.0, 6104.0], [5900.0, 6104.0]);
    w.input(ev("down", 5850.0, 6104.0));
    w.input(ev("up", 5850.0, 6104.0));
    assert!(w.sel().contains(&i));
    let before = bytes(&mut w);
    // in der Mitte (Griff "Mitte") und am Ende (Griff "Ende"): je 1 pt Zittern
    for p in [[5850.0, 6104.0], [5900.0, 6104.0]] {
        w.input(ev("down", p[0] + 0.3, p[1] + 0.2));
        w.input(ev("move", p[0] + 1.3, p[1] + 1.2));
        let out = w.input(ev("up", p[0] + 1.3, p[1] + 1.2));
        eprintln!("bei {p:?}: committed {:?}", out.committed);
    }
    assert_eq!(bytes(&mut w), before, "ein Klick mit Zittern hat die Leitung verändert");
}

/// Leitungsstück an der Mitte quer ziehen (Auswahl-Werkzeug), systematisch über die Leitungen von Blatt 12: keine schrägen
/// Stücke, keine verlorenen Anschlussverbindungen, Rückgängig stellt her.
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
    let cands: Vec<[f64; 4]> = lines(&w).into_iter().map(|(_, l)| l).filter(|l| ((l[2] - l[0]).powi(2) + (l[3] - l[1]).powi(2)).sqrt() > 60.0).collect();
    for l in cands.iter().step_by(3).take(40) {
        let m = [(l[0] + l[2]) / 2.0, (l[1] + l[3]) / 2.0];
        let vertical = (l[0] - l[2]).abs() < 0.01;
        let d = if vertical { [20.0, 0.0] } else { [0.0, 20.0] };
        let before = bytes(&mut w);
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
            fails.push(format!("Leitung {l:?}: nicht verschoben (Vorschau {})", mv.drag.is_some()));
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
    eprintln!("geprüft {checked}, Abweichungen {}", fails.len());
    for f in fails.iter().take(20) {
        eprintln!("  {f}");
    }
    assert!(fails.is_empty());
}

/// Kreuzung mit Punkt: Klick genau auf den Punkt und ziehen
#[test]
fn drag_on_junction_dot() {
    let (mut w, _p) = open("p6");
    exec(&mut w, "tool.line");
    // waagrechte Leitung, dann eine senkrechte, die mitten darauf beginnt (Punkt kommt)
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
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    let dots: Vec<P> = doc.objects.iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt").map(|v| [v[0], v[1]])).filter(|p| p[0] > 5990.0).collect();
    eprintln!("P6 Punkte {dots:?}");
    let hv = w.input(ev("move", 6100.0, y)).hover;
    let kinds: Vec<String> = hv.iter().map(|i| w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().obj(*i).unwrap().raw_kind()).collect();
    w.input(ev("down", 6100.0, y));
    w.input(ev("move", 6130.0, y + 30.0));
    w.input(ev("up", 6130.0, y + 30.0));
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    let dots1: Vec<P> = doc.objects.iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt").map(|v| [v[0], v[1]])).filter(|p| p[0] > 5990.0).collect();
    assert!(kinds.iter().all(|k| k == "Line"), "auf dem Abzweigpunkt zeigt der Hover die Leitung: {kinds:?}");
    eprintln!("P6 Hover {kinds:?} Punkte nachher {dots1:?} Leitungen {:?}", lines(&w).into_iter().filter(|(_, l)| l[0] > 5990.0).collect::<Vec<_>>());
}

/// Knick ziehen (zwei Leitungen), eine Rasterzeile quer, tol 5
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
