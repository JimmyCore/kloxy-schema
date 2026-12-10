//! Tests des Fangs: Fangordnung, Magnet, Auf-Leitung, Schnittpunkt, erworbene Spurpunkte, Alt, absolutes Ziehen.

use super::snap::{SnapKind, MAX_ACQUIRED};
use super::tools::{Drag, InputEv, Tool};
use crate::workspace::Workspace;
use kxewf::draw::P;

fn open_a3() -> Workspace {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let mut w = Workspace::open(&p);
    super::big_test_page(&mut w, PAGE);
    w
}

const PAGE: i64 = 12;

/// Leitung ohne Verbindungspunkte (für kontrollierte Fälle weit ausserhalb des Blatts).
fn put_line(w: &mut Workspace, a: P, b: P) {
    let st = kxewf::session::default_line_style();
    w.doc.session.as_mut().unwrap().add_line(PAGE, a, b, &st).expect("Leitung");
    w.doc.touch(PAGE);
}

fn ev(kind: &str, x: f64, y: f64, alt: bool) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt, ctrl: false }
}

/// Ein Rasterpunkt entlang einer Achse, so wie der Fang ihn bildet.
fn on_grid(w: &Workspace, v: f64, axis: usize) -> f64 {
    let (g, z) = w.doc.grid_of(PAGE);
    z[axis] + ((v - z[axis]) / g).round() * g
}

/// Reihenfolge: Leitungsende vor Schnittpunkt vor Leitung vor Raster.
#[test]
fn snap_order_end_cross_line_grid() {
    let mut w = open_a3();
    w.set_grid_snap(true);
    w.set_track(false);
    // waagrechte und senkrechte Leitung, die sich in (4100, 4000) kreuzen
    put_line(&mut w, [4000.0, 4000.0], [4200.0, 4000.0]);
    put_line(&mut w, [4100.0, 3900.0], [4100.0, 4100.0]);
    // Schnittpunkt
    let (p, pin) = w.snap_point(PAGE, [4100.5, 4000.5], 3.0);
    assert_eq!((p, pin), ([4100.0, 4000.0], false));
    assert_eq!(w.tool.snap_kind.get(), SnapKind::Cross);
    // Leitungsende schlägt alles andere
    let (p, _) = w.snap_point(PAGE, [4200.5, 4000.5], 3.0);
    assert_eq!(p, [4200.0, 4000.0]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::End);
    // auf der Leitung (halber Radius = 3 pt): entlang der Leitung aufs Raster, quer auf der Leitung
    let want_x = on_grid(&w, 4053.0, 0);
    let (p, pin) = w.snap_point(PAGE, [4053.0, 4002.0], 3.0);
    assert_eq!((p, pin), ([want_x, 4000.0], false));
    assert_eq!(w.tool.snap_kind.get(), SnapKind::OnLine);
    // senkrecht ebenso
    let want_y = on_grid(&w, 3953.0, 1);
    let (p, _) = w.snap_point(PAGE, [4101.5, 3953.0], 3.0);
    assert_eq!(p, [4100.0, want_y]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::OnLine);
    // zu weit von jeder Leitung (mehr als der halbe Radius): Raster
    let (p, _) = w.snap_point(PAGE, [4053.0, 4009.0], 3.0);
    assert_eq!(p, [on_grid(&w, 4053.0, 0), on_grid(&w, 4009.0, 1)]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::Grid);
    // Fang auf der Leitung ohne Raster: frei entlang der Leitung
    w.set_grid_snap(false);
    let (p, _) = w.snap_point(PAGE, [4053.3, 4002.0], 3.0);
    assert_eq!(p, [4053.3, 4000.0]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::OnLine);
}

/// Der Fangradius der Einstellung gilt in Pixeln: `tol` sind fünf Pixel, der Radius zehn.
#[test]
fn reach_follows_the_pixel_radius() {
    let w = open_a3();
    assert!((w.doc.snap_reach(3.0) - 6.0).abs() < 1e-9, "Vorgabe 10 px = 2 × tol");
    assert!((w.doc.snap_reach(0.5) - 1.0).abs() < 1e-9);
}

/// Magnet: ein gepackter Punkt hält bis zum 1,5-fachen Radius; ein naher anderer löst ihn erst mit Abstand ab.
#[test]
fn magnet_holds_and_switches_with_margin() {
    let mut w = open_a3();
    w.set_grid_snap(true);
    put_line(&mut w, [5000.0, 5000.0], [5000.0, 5100.0]);
    // zwei Endpunkte 8 pt nebeneinander (Radius 6)
    put_line(&mut w, [5008.0, 5000.0], [5008.0, 5100.0]);
    let at = |w: &Workspace, x: f64| w.snap_point(PAGE, [x, 5000.3], 3.0).0;
    assert_eq!(at(&w, 5001.0), [5000.0, 5000.0]);
    // B ist nur 1 pt näher: der gehaltene Punkt bleibt (kein Flackern)
    assert_eq!(at(&w, 5004.5), [5000.0, 5000.0]);
    // B ist deutlich näher: Wechsel
    assert_eq!(at(&w, 5006.5), [5008.0, 5000.0]);
    // und jetzt hält B
    assert_eq!(at(&w, 5003.6), [5008.0, 5000.0]);
}

/// Haltezone: über den Fangradius hinaus bis 1,5 × Radius; danach frei. Blatt-Stand und Zoom verwerfen den Halt.
#[test]
fn magnet_extends_to_one_and_a_half_radii_and_resets() {
    let mut w = open_a3();
    w.set_grid_snap(false);
    put_line(&mut w, [6000.0, 6000.0], [6000.0, 6100.0]);
    let q = |w: &Workspace, dx: f64, tol: f64| w.snap_point(PAGE, [6000.0 + dx, 6000.0], tol).0;
    assert_eq!(q(&w, 3.0, 3.0), [6000.0, 6000.0]);
    // 8 pt: ausserhalb des Radius (6), innerhalb des Halts (9)
    assert_eq!(q(&w, 8.0, 3.0), [6000.0, 6000.0]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::End);
    // 9,5 pt: Halt gelöst
    assert_eq!(q(&w, 9.5, 3.0), [6009.5, 6000.0]);
    // ohne Halt reicht der Radius allein nicht bei 8 pt
    assert_eq!(q(&w, 8.0, 3.0), [6008.0, 6000.0]);
    // anderer Zoom (tol): der Halt gilt nicht mehr
    assert_eq!(q(&w, 3.0, 3.0), [6000.0, 6000.0]);
    assert_eq!(q(&w, 4.5, 2.0), [6004.5, 6000.0], "Radius 4 bei tol 2: der Halt aus tol 3 gilt nicht");
    // neuer Stand des Blatts verwirft den Halt
    assert_eq!(q(&w, 2.0, 3.0), [6000.0, 6000.0]);
    put_line(&mut w, [7000.0, 7000.0], [7100.0, 7000.0]);
    assert_eq!(q(&w, 8.0, 3.0), [6008.0, 6000.0]);
    // Werkzeugwechsel und Abbruch verwerfen den Halt ebenfalls
    assert_eq!(q(&w, 2.0, 3.0), [6000.0, 6000.0]);
    w.set_tool(Tool::Point);
    assert_eq!(q(&w, 8.0, 3.0), [6008.0, 6000.0]);
    assert_eq!(q(&w, 2.0, 3.0), [6000.0, 6000.0]);
    w.tool.cancel();
    assert_eq!(q(&w, 8.0, 3.0), [6008.0, 6000.0]);
}

/// Alt gehalten: weder Raster noch Punkte noch Spur; die Eingabe meldet „frei“.
#[test]
fn alt_gives_the_free_pointer() {
    let mut w = open_a3();
    put_line(&mut w, [4000.0, 4000.0], [4200.0, 4000.0]);
    assert!(crate::exec(&mut w, "tool.point").ok);
    let raw = [4200.4, 4000.3];
    let out = w.input(ev("move", raw[0], raw[1], false));
    assert_eq!(out.snap, Some([4200.0, 4000.0]));
    let out = w.input(ev("move", raw[0], raw[1], true));
    assert_eq!(out.snap, Some(raw));
    assert_eq!(out.snap_kind, Some(SnapKind::Free));
    // ohne Alt fängt der Fang wieder (der Zustand klebt nicht)
    let out = w.input(ev("move", raw[0], raw[1], false));
    assert_eq!(out.snap, Some([4200.0, 4000.0]));
    // ein Klick mit Alt setzt den Punkt frei
    let n = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len();
    let out = w.input(ev("down", raw[0], raw[1], true));
    assert!(out.committed.is_some());
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    assert_eq!(doc.objects.len(), n + 1);
    let pt = doc.objects.last().unwrap().raw_nums("pt").unwrap();
    assert_eq!([pt[0], pt[1]], raw);
}

/// Spuren laufen nur vom Startpunkt und von erworbenen Punkten (Ruhen des Zeigers = `dwell`), nicht von allen Punkten des Blatts.
#[test]
fn tracks_come_only_from_acquired_points() {
    let mut w = open_a3();
    w.set_grid_snap(false);
    w.set_track(true);
    put_line(&mut w, [7000.0, 7000.0], [7100.0, 7000.0]);
    assert!(crate::exec(&mut w, "tool.line").ok);
    // der Zeiger zieht an einem fernen Punkt in gleicher Höhe vorbei: keine Spur (früher gab es sie von jedem Punkt)
    let out = w.input(ev("move", 7400.0, 7002.0, false));
    assert!(out.tracks.is_empty(), "keine Spur ohne erworbenen Punkt: {:?}", out.tracks);
    assert_eq!(out.snap, Some([7400.0, 7002.0]));
    assert!(out.acquired.is_empty());
    // der Zeiger ruht auf dem Leitungsende: erworben
    let out = w.input(ev("dwell", 7100.5, 7000.5, false));
    assert_eq!(out.acquired, vec![[7100.0, 7000.0]]);
    // jetzt zieht die senkrechte Spur des erworbenen Punkts den Zeiger, die waagrechte ebenso
    let out = w.input(ev("move", 7101.5, 7400.0, false));
    assert_eq!(out.snap, Some([7100.0, 7400.0]));
    assert_eq!(out.snap_kind, Some(SnapKind::Track));
    assert_eq!(out.tracks, vec![[7100.0, 7000.0, 7100.0, 7400.0]]);
    let out = w.input(ev("move", 7400.0, 7001.5, false));
    assert_eq!(out.snap, Some([7400.0, 7000.0]));
    // Alt: keine Spur
    let out = w.input(ev("move", 7400.0, 7001.5, true));
    assert!(out.tracks.is_empty());
    assert_eq!(out.snap, Some([7400.0, 7001.5]));
    // Abbruch verwirft die erworbenen Punkte
    let out = w.input(ev("cancel", 0.0, 0.0, false));
    assert!(out.acquired.is_empty());
    let out = w.input(ev("move", 7101.5, 7400.0, false));
    assert!(out.tracks.is_empty());
}

/// Ruhen auf nichts erwirbt nichts; im Auswahl-Werkzeug auch nicht; die Zahl ist begrenzt, der älteste fällt heraus.
#[test]
fn acquiring_is_limited_and_needs_a_point() {
    let mut w = open_a3();
    w.set_grid_snap(false);
    w.set_track(true);
    for k in 0..10 {
        put_line(&mut w, [8000.0 + 100.0 * k as f64, 8000.0], [8000.0 + 100.0 * k as f64, 8050.0]);
    }
    assert!(crate::exec(&mut w, "tool.select").ok);
    let out = w.input(ev("dwell", 8000.0, 8000.0, false));
    assert!(out.acquired.is_empty(), "im Auswahl-Werkzeug wird nichts erworben");
    assert!(crate::exec(&mut w, "tool.line").ok);
    let out = w.input(ev("dwell", 8350.0, 8025.0, false));
    assert!(out.acquired.is_empty(), "ins Leere ruhen erwirbt nichts");
    for k in 0..10 {
        w.input(ev("dwell", 8000.0 + 100.0 * k as f64, 8000.0, false));
    }
    let out = w.input(ev("move", 8000.0, 8000.0, false));
    assert_eq!(out.acquired.len(), MAX_ACQUIRED);
    assert!(!out.acquired.contains(&[8000.0, 8000.0]), "der älteste ist herausgefallen");
    assert!(out.acquired.contains(&[8900.0, 8000.0]));
    // derselbe Punkt zweimal: nur einmal
    w.input(ev("dwell", 8900.0, 8000.0, false));
    let out = w.input(ev("move", 8000.0, 8000.0, false));
    assert_eq!(out.acquired.len(), MAX_ACQUIRED);
}

/// Das erste Gerät mit Anschluss auf dem Blatt: Objektnummern seiner Gruppe.
fn first_device(w: &Workspace) -> Vec<kxmodel::ElementId> {
    let s = w.doc.session.as_ref().unwrap();
    let doc = s.doc(PAGE).unwrap();
    let pin = doc.objects.iter().position(|o| o.raw_kind() == "sAns").expect("Anschluss");
    s.expand_groups(PAGE, &[w.doc.id_at(PAGE, pin)])
}

fn pins_of(w: &Workspace, ids: &[kxmodel::ElementId]) -> Vec<P> {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    ids.iter().filter_map(|i| doc.obj(*i)).filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt")).map(|v| [v[0], v[1]]).collect()
}

fn line_ends(w: &Workspace) -> Vec<P> {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    doc.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).flat_map(|v| [[v[0], v[1]], [v[2], v[3]]]).collect()
}

fn slanted_lines(w: &Workspace) -> usize {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    doc.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).filter(|v| (v[0] - v[2]).abs() > 0.01 && (v[1] - v[3]).abs() > 0.01).count()
}

/// Ziehen rastet absolut: ein schief liegendes Gerät kommt mit seinem ersten Anschluss aufs Raster, die Leitungen am Gerät
/// bleiben verbunden und waagrecht/senkrecht; ein Zittern beim Klicken verschiebt nichts; Alt zieht frei.
#[test]
fn dragging_snaps_the_anchor_absolutely_and_keeps_wires_attached() {
    let mut w = open_a3();
    w.set_grid_snap(true);
    let ids = first_device(&w);
    // das Gerät um (3, 4) neben das Raster rücken (Leitungen folgen wie beim Verschieben)
    {
        let s = w.doc.session.as_mut().unwrap();
        s.move_with_wires(PAGE, &ids, [3.0, 4.0], &super::tools::follow_route, true);
    }
    w.doc.touch(PAGE);
    let ids = first_device(&w);
    let pins = pins_of(&w, &ids);
    let anchor = pins[0];
    assert!((anchor[0] - on_grid(&w, anchor[0], 0)).abs() > 0.5 || (anchor[1] - on_grid(&w, anchor[1], 1)).abs() > 0.5, "Bezugspunkt liegt schief");
    assert_eq!(w.doc.drag_anchor(PAGE, &ids), Some(anchor));
    let slanted0 = slanted_lines(&w);
    let ends0 = line_ends(&w);
    let connected: Vec<P> = pins.iter().copied().filter(|p| ends0.iter().any(|e| (e[0] - p[0]).abs() < 0.01 && (e[1] - p[1]).abs() < 0.01)).collect();
    w.select_ids(PAGE, ids.clone());
    let start = [anchor[0] + 2.0, anchor[1] + 2.0];
    let begin = |w: &mut Workspace| {
        w.tool.drag = Some(Drag { page: PAGE, start, moved: ids.clone(), d: [0.0, 0.0], anchor: w.doc.drag_anchor(PAGE, &ids), active: false, exact: false, pins: vec![], frame: None });
    };
    // Zittern (1 pt bei tol 3): keine Bewegung, nichts zu speichern
    begin(&mut w);
    let out = w.input(ev("move", start[0] + 1.0, start[1] - 1.0, false));
    assert_eq!(out.drag.as_ref().map(|d| d.d), Some([0.0, 0.0]));
    let out = w.input(ev("up", start[0] + 1.0, start[1] - 1.0, false));
    assert!(out.committed.is_none(), "Zittern ändert nichts");
    // Alt: freier Versatz
    begin(&mut w);
    let out = w.input(ev("move", start[0] + 17.3, start[1] + 9.9, true));
    let d = out.drag.as_ref().expect("Vorschau").d;
    assert!((d[0] - 17.3).abs() < 1e-9 && (d[1] - 9.9).abs() < 1e-9, "Alt: freier Versatz, nicht gerastert: {d:?}");
    w.tool.drag = None;
    // echtes Ziehen: der Bezugspunkt landet auf dem Raster
    begin(&mut w);
    let out = w.input(ev("move", start[0] + 33.0, start[1] + 21.0, false));
    let d = out.drag.as_ref().expect("Vorschau").d;
    let target = [anchor[0] + d[0], anchor[1] + d[1]];
    assert!((target[0] - on_grid(&w, target[0], 0)).abs() < 1e-6 && (target[1] - on_grid(&w, target[1], 1)).abs() < 1e-6, "Ziel {target:?} liegt nicht im Raster");
    // das Ziel liegt in der Nähe der Zeigerstelle (bis ein halbes Raster daneben)
    let (g, _) = w.doc.grid_of(PAGE);
    assert!((target[0] - (anchor[0] + 33.0)).abs() <= g / 2.0 + 1e-6 && (target[1] - (anchor[1] + 21.0)).abs() <= g / 2.0 + 1e-6);
    let out = w.input(ev("up", start[0] + 33.0, start[1] + 21.0, false));
    assert!(out.committed.is_some());
    let moved = pins_of(&w, &first_device(&w));
    assert!((moved[0][0] - target[0]).abs() < 1e-6 && (moved[0][1] - target[1]).abs() < 1e-6, "Gerät steht am Ziel");
    // Leitungen bleiben am Gerät und es entstehen keine schrägen Stücke
    let ends1 = line_ends(&w);
    for (k, p) in pins.iter().enumerate() {
        if connected.contains(p) {
            let np = moved[k];
            assert!(ends1.iter().any(|e| (e[0] - np[0]).abs() < 0.01 && (e[1] - np[1]).abs() < 0.01), "Anschluss {k} hat seine Leitung verloren");
        }
    }
    assert!(slanted_lines(&w) <= slanted0, "schräge Leitungen: vorher {slanted0}, nachher {}", slanted_lines(&w));
    // rückgängig stellt genau den Stand davor her
    assert!(w.undo());
    assert_eq!(pins_of(&w, &first_device(&w)), pins);
}

fn last_line(w: &Workspace) -> [f64; 4] {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    let v = doc.objects.iter().rev().find(|o| o.raw_kind() == "Line").and_then(|o| o.raw_nums("line")).expect("Leitung");
    [v[0], v[1], v[2], v[3]]
}

/// Verschieben-Werkzeug: Basis- und Zielpunkt werden gefangen, der Versatz ist genau ihr Abstand (kein zweites Runden aufs Raster).
#[test]
fn move_tool_uses_the_snapped_points_exactly() {
    let mut w = open_a3();
    w.set_grid_snap(true);
    // Leitung mit Enden neben dem Raster; das Ziel (Leitungsende) liegt ebenfalls neben dem Raster
    put_line(&mut w, [9003.0, 9004.0], [9103.0, 9004.0]);
    let moving = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len() - 1;
    put_line(&mut w, [9500.0, 9300.0], [9600.0, 9300.0]);
    put_line(&mut w, [9507.0, 9309.0], [9607.0, 9309.0]);
    w.select(PAGE, vec![moving]);
    assert!(w.start_move().is_ok());
    // Basispunkt: das Ende (9003, 9004); Ziel: das Ende (9507, 9309): Abstand (504, 305), nicht auf Raster
    w.input(ev("down", 9003.4, 9004.3, false));
    let out = w.input(ev("move", 9507.3, 9309.2, false));
    assert_eq!(out.drag.as_ref().map(|d| d.d), Some([504.0, 305.0]), "Vorschau: Abstand der gefangenen Punkte");
    let out = w.input(ev("down", 9507.3, 9309.2, false));
    assert!(out.committed.is_some());
    let l = w
        .doc
        .session
        .as_ref()
        .unwrap()
        .doc(PAGE)
        .unwrap()
        .objects
        .iter()
        .filter(|o| o.raw_kind() == "Line")
        .filter_map(|o| o.raw_nums("line"))
        .any(|v| (v[0] - 9507.0).abs() < 1e-6 && (v[1] - 9309.0).abs() < 1e-6 && (v[2] - 9607.0).abs() < 1e-6);
    assert!(l, "die Leitung liegt mit ihrem Ende genau auf dem Zielpunkt");
    let _ = last_line(&w);
}

/// Der Startpunkt der laufenden Leitung ist kein Fangziel und wird nicht gehalten: der erste Rasterschritt daneben ist zeichenbar.
#[test]
fn the_start_of_a_line_does_not_hold_the_pointer() {
    let mut w = open_a3();
    w.set_grid_snap(true);
    w.set_track(false);
    put_line(&mut w, [5000.0, 5000.0], [5000.0, 5100.0]);
    assert!(crate::exec(&mut w, "tool.line").ok);
    // Start am Leitungsende
    w.input(ev("move", 5000.2, 5000.1, false));
    let out = w.input(ev("down", 5000.2, 5000.1, false));
    assert_eq!(out.snap, Some([5000.0, 5000.0]));
    // 8 pt daneben (Radius 6, Halt 9): früher hielt das Ende den Zeiger, jetzt rastet er aufs Raster
    let (g, _) = w.doc.grid_of(PAGE);
    let out = w.input(ev("move", 5008.0, 5000.2, false));
    assert_eq!(out.snap, Some([on_grid(&w, 5008.0, 0), on_grid(&w, 5000.2, 1)]), "Raster {g}");
    assert_eq!(out.snap_kind, Some(SnapKind::Grid));
    // andere Leitungsenden fangen weiter, und halten
    put_line(&mut w, [5020.0, 5000.0], [5020.0, 5100.0]);
    let out = w.input(ev("move", 5019.0, 5000.2, false));
    assert_eq!(out.snap, Some([5020.0, 5000.0]));
    assert_eq!(out.snap_kind, Some(SnapKind::End));
}

/// Erworben wird der Punkt, den die Marke zeigt (der gehaltene), nicht ein anderer, der zufällig näher ist.
#[test]
fn acquiring_takes_the_point_the_mark_shows() {
    let mut w = open_a3();
    w.set_grid_snap(true);
    w.set_track(true);
    put_line(&mut w, [5000.0, 5000.0], [5000.0, 5100.0]);
    put_line(&mut w, [5008.0, 5000.0], [5008.0, 5100.0]);
    assert!(crate::exec(&mut w, "tool.line").ok);
    let out = w.input(ev("move", 5001.0, 5000.3, false));
    assert_eq!(out.snap, Some([5000.0, 5000.0]));
    // 4,5 pt: B ist näher, aber der Magnet hält A
    let out = w.input(ev("move", 5004.5, 5000.3, false));
    assert_eq!(out.snap, Some([5000.0, 5000.0]));
    let out = w.input(ev("dwell", 5004.5, 5000.3, false));
    assert_eq!(out.acquired, vec![[5000.0, 5000.0]]);
    // Ruhen auf dem Raster erwirbt nichts
    let out = w.input(ev("dwell", 5400.0, 5400.0, false));
    assert_eq!(out.acquired.len(), 1);
}

/// Rückgängig: erworbene Punkte, die es nicht mehr gibt, fallen weg.
#[test]
fn acquired_points_vanish_with_their_objects() {
    let mut w = open_a3();
    w.set_grid_snap(false);
    w.set_track(true);
    assert!(crate::exec(&mut w, "tool.line").ok);
    w.doc.checkpoint();
    put_line(&mut w, [8000.0, 8000.0], [8100.0, 8000.0]);
    let out = w.input(ev("dwell", 8100.2, 8000.1, false));
    assert_eq!(out.acquired, vec![[8100.0, 8000.0]]);
    assert!(w.undo());
    let out = w.input(ev("move", 8300.0, 8000.0, false));
    assert!(out.acquired.is_empty(), "Phantom: {:?}", out.acquired);
    assert!(out.tracks.is_empty());
    assert!(w.redo());
    let out = w.input(ev("move", 8300.0, 8000.0, false));
    assert!(out.acquired.is_empty(), "einmal verworfen bleibt verworfen");
}

/// Absurde (endliche) Zeigerwerte beim Ziehen: keine Panik, nichts Unendliches im Dokument.
#[test]
fn dragging_with_absurd_pointer_values_keeps_the_document_finite() {
    for snap in [true, false] {
        let mut w = open_a3();
        w.set_grid_snap(snap);
        let ids = first_device(&w);
        w.select_ids(PAGE, ids.clone());
        let start = w.doc.drag_anchor(PAGE, &ids).unwrap();
        w.tool.drag = Some(Drag { page: PAGE, start, moved: ids.clone(), d: [0.0, 0.0], anchor: w.doc.drag_anchor(PAGE, &ids), active: false, exact: false, pins: vec![], frame: None });
        w.input(ev("move", 1.7e308, -1.7e308, false));
        let out = w.input(ev("up", 1.7e308, -1.7e308, false));
        let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
        let bad = doc.objects.iter().any(|o| ["line", "pt", "rect"].iter().any(|k| o.raw_nums(k).is_some_and(|v| v.iter().any(|x| !x.is_finite()))));
        assert!(!bad, "nicht endliche Koordinaten im Dokument (Fang {snap}, committed {:?})", out.committed);
    }
}

/// Weit herausgezoomt (grosse Fangtoleranz in Blatteinheiten) bleibt die Rasterzeile neben einer Leitung erreichbar.
#[test]
fn the_grid_row_next_to_a_line_stays_reachable_when_zoomed_out() {
    let mut w = open_a3();
    w.set_grid_snap(true);
    w.set_track(false);
    put_line(&mut w, [4000.0, 4000.0], [4200.0, 4000.0]);
    let (g, _) = w.doc.grid_of(PAGE);
    // tol = 2 × Rasterweite: der halbe Radius (10 px) wäre eine ganze Rasterweite
    let tol = 2.0 * g;
    let near_next_row = [4053.0, 4000.0 + 0.7 * g];
    let (p, _) = w.snap_point(PAGE, near_next_row, tol);
    assert_eq!(p[1], on_grid(&w, 4000.0 + 0.7 * g, 1), "die nächste Rasterzeile, nicht die Leitung");
    assert_eq!(w.tool.snap_kind.get(), SnapKind::Grid);
    // dicht an der Leitung (unter 0,45 Raster) rastet es auf die Leitung
    let (p, _) = w.snap_point(PAGE, [4053.0, 4000.0 + 0.3 * g], tol);
    assert_eq!(p[1], 4000.0);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::OnLine);
}

/// Der Magnet hält keinen Punkt, den es nach Rückgängig nicht mehr gibt.
#[test]
fn the_magnet_forgets_points_removed_by_undo() {
    let mut w = open_a3();
    w.set_grid_snap(false);
    w.doc.checkpoint();
    put_line(&mut w, [6000.0, 6000.0], [6000.0, 6100.0]);
    assert_eq!(w.snap_point(PAGE, [6001.0, 6000.0], 3.0).0, [6000.0, 6000.0]);
    // 8 pt: im Haltebereich (9), ausserhalb des Radius (6)
    assert_eq!(w.snap_point(PAGE, [6008.0, 6000.0], 3.0).0, [6000.0, 6000.0]);
    assert!(w.undo());
    assert_eq!(w.snap_point(PAGE, [6008.0, 6000.0], 3.0).0, [6008.0, 6000.0], "der gehaltene Punkt ist weg");
    assert!(w.redo());
    assert_eq!(w.snap_point(PAGE, [6008.0, 6000.0], 3.0).0, [6008.0, 6000.0], "nach Wiederholen fängt erst der Radius wieder");
}
