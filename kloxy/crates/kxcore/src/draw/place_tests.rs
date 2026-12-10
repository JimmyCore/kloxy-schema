//! Tests des Symbol-Werkzeugs: der Plan der Vorschau ist genau das, was der Klick tut (Einbinden in Leitungen,
//! Magnet, Drehen und Spiegeln, Alt, Rückgängig, Löschen schliesst die Leitung wieder).

use super::tools::{InputEv, Tool};
use crate::commands::{exec, exec_arg};
use crate::workspace::Workspace;
use kxewf::draw::P;

const PAGE: i64 = 12;
/// Weit ausserhalb des Blatts: nichts vom Blatt stört.
const FAR: P = [6000.0, 6000.0];

fn open_a3() -> Workspace {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let mut w = Workspace::open(&p);
    super::big_test_page(&mut w, PAGE);
    w
}

fn ev(kind: &str, x: f64, y: f64, alt: bool) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt, ctrl: false }
}

fn put_line(w: &mut Workspace, a: P, b: P) -> usize {
    let st = kxewf::session::default_line_style();
    w.doc.session.as_mut().unwrap().add_line(PAGE, a, b, &st).expect("Leitung");
    w.doc.touch(PAGE);
    w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len() - 1
}

fn count(w: &Workspace) -> usize {
    w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len()
}

fn line(w: &Workspace, i: usize) -> [f64; 4] {
    let v = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects[i].raw_nums("line").expect("line");
    [v[0], v[1], v[2], v[3]]
}

/// Alle Leitungen des Blatts als Liste (Objektnummer, Stück).
fn lines(w: &Workspace) -> Vec<(usize, [f64; 4])> {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    (0..doc.objects.len()).filter(|i| doc.objects[*i].raw_kind() == "Line").map(|i| (i, line(w, i))).collect()
}

/// Anschlüsse der Objekte ab `from` (das gesetzte Gerät).
fn placed_pins(w: &Workspace, from: usize) -> Vec<P> {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    doc.objects[from..].iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt").map(|v| [v[0], v[1]])).collect()
}

fn start(w: &mut Workspace, name: &str) -> String {
    let id = w.doc.book.search(name, false, 5).first().unwrap_or_else(|| panic!("Symbol {name}")).id.clone();
    assert!(exec_arg(w, "tool.place", Some(&id)).ok);
    assert_eq!(w.tool(), Tool::Place);
    id
}

fn close(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

/// Eine Leitung durch alle Anschlüsse des Symbols auf seiner Achse, mit Rand; die Zeigerlage gegenüber dem Einfügepunkt
/// `at0` ist leicht daneben (innerhalb des Magnetradius). Liefert Leitungsnummer und Zeiger.
fn wire_through_pins(w: &mut Workspace, at0: P, skew: f64) -> (usize, P) {
    let g = w.ensure_place_geom().expect("Symbolgeometrie");
    let pins = g.pins.clone();
    assert!(pins.len() >= 2, "Symbol mit zwei Anschlüssen erwartet");
    let (p0, p1) = (pins[0], pins[1]);
    if (p0[0] - p1[0]).abs() < 1e-6 {
        let x = at0[0] + p0[0] + skew;
        let (lo, hi) = (p0[1].min(p1[1]), p0[1].max(p1[1]));
        let i = put_line(w, [x, at0[1] + lo - 60.0], [x, at0[1] + hi + 60.0]);
        (i, [at0[0] + 2.0, at0[1] + 1.0])
    } else {
        assert!((p0[1] - p1[1]).abs() < 1e-6, "Anschlüsse nicht achsenparallel: {pins:?}");
        let y = at0[1] + p0[1] + skew;
        let (lo, hi) = (p0[0].min(p1[0]), p0[0].max(p1[0]));
        let i = put_line(w, [at0[0] + lo - 60.0, y], [at0[0] + hi + 60.0, y]);
        (i, [at0[0] + 1.0, at0[1] + 2.0])
    }
}

/// Ein Schliesser auf einer Leitung: die Vorschau nennt Leitung, Lücke und Anschlüsse; der Klick tut genau das; Rückgängig ist ein Schritt.
#[test]
fn preview_equals_the_click_for_a_device_on_a_wire() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    let at0 = [FAR[0] + 100.0, FAR[1]];
    // die Leitung liegt 3 pt neben dem Raster: der Magnet muss das Gerät auf sie ziehen
    let (wi, raw) = wire_through_pins(&mut w, at0, 3.0);
    let whole = line(&w, wi);
    let n0 = count(&w);
    let lines0 = lines(&w);
    let out = w.input(ev("move", raw[0], raw[1], false));
    let plan = out.place_plan.expect("Plan");
    assert!(plan.bind, "{plan:?}");
    assert_eq!(plan.wires, vec![whole], "die Leitung, in die eingebunden wird");
    assert_eq!(plan.gaps.len(), 1);
    assert!(plan.magnet, "der Einfügepunkt wurde auf die Leitung gezogen");
    let axis = w.ensure_place_geom().expect("Geometrie").pins[0];
    let on_wire = if (whole[0] - whole[2]).abs() < 1e-9 { plan.at[0] + axis[0] } else { plan.at[1] + axis[1] };
    assert!((on_wire - if (whole[0] - whole[2]).abs() < 1e-9 { whole[0] } else { whole[1] }).abs() < 1e-9, "der Anschluss liegt auf der Leitung");
    assert!(plan.pins.iter().take(2).all(|p| p.connected), "die zwei Anschlüsse auf der Leitung sind verbunden: {:?}", plan.pins);
    assert!(plan.hint.contains("bindet"), "{}", plan.hint);
    assert_eq!(out.snap, Some(plan.at));
    assert_eq!(out.snap_kind, Some(super::snap::SnapKind::Insert));
    // Klick
    let out = w.input(ev("down", raw[0], raw[1], false));
    assert!(out.committed.is_some(), "{}", out.message);
    let gap = plan.gaps[0];
    // die Leitung ist an der Lücke aufgetrennt: Vorschau == Ergebnis
    let after = lines(&w);
    let first = after.iter().find(|(i, _)| *i == wi).expect("Leitung bleibt").1;
    let second = after.iter().find(|(i, _)| *i >= n0).expect("zweites Stück").1;
    assert!(close([first[0], first[1]], [whole[0], whole[1]]) && close([first[2], first[3]], [gap[0], gap[1]]), "{first:?} {gap:?}");
    assert!(close([second[0], second[1]], [gap[2], gap[3]]) && close([second[2], second[3]], [whole[2], whole[3]]), "{second:?} {gap:?}");
    // die Anschlüsse des Geräts liegen dort, wo der Plan sie zeigte
    let pins = placed_pins(&w, n0);
    for p in &plan.pins {
        assert!(pins.iter().any(|q| close(*q, p.p)), "Anschluss {:?} fehlt in {pins:?}", p.p);
    }
    // ein Schritt Rückgängig stellt alles her
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0);
    assert_eq!(lines(&w), lines0);
}

/// Alt: ohne Fang und ohne Einbinden. Der Klick setzt das Gerät frei und lässt die Leitung heil.
#[test]
fn alt_places_without_binding() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    let at0 = [FAR[0] + 300.0, FAR[1]];
    let (wi, raw) = wire_through_pins(&mut w, at0, 0.0);
    let whole = line(&w, wi);
    let out = w.input(ev("move", raw[0], raw[1], true));
    let plan = out.place_plan.expect("Plan");
    assert!(!plan.bind && plan.gaps.is_empty() && !plan.magnet, "{plan:?}");
    assert_eq!(plan.at, raw, "frei: der Zeiger, ohne Raster");
    let n0 = count(&w);
    let out = w.input(ev("down", raw[0], raw[1], true));
    assert!(out.committed.is_some());
    assert_eq!(line(&w, wi), whole, "die Leitung bleibt ganz");
    assert_eq!(lines(&w).iter().filter(|(i, _)| *i >= n0).count(), 0, "kein zweites Stück");
}

/// Die Leitung liegt quer zur Achse des Symbols: „R: passend drehen“; nach dem Drehen bindet es ein, und die Anschlüsse des
/// gesetzten Geräts liegen genau dort, wo der Plan sie zeigt (in allen vier Drehungen und gespiegelt).
#[test]
fn turning_makes_it_fit_and_the_plan_pins_equal_the_placed_pins() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    let at0 = [FAR[0] + 500.0, FAR[1]];
    // Leitung quer zur Achse: Anschlüsse senkrecht, Leitung waagrecht (oder umgekehrt)
    let g = w.ensure_place_geom().expect("Symbolgeometrie");
    let vertical = (g.pins[0][0] - g.pins[1][0]).abs() < 1e-6;
    let (a, b) = if vertical { ([at0[0] - 80.0, at0[1] + 1.0], [at0[0] + 80.0, at0[1] + 1.0]) } else { ([at0[0] + 1.0, at0[1] - 80.0], [at0[0] + 1.0, at0[1] + 80.0]) };
    drop(g);
    put_line(&mut w, a, b);
    let raw = [at0[0] + 2.0, at0[1] + 2.0];
    let plan = w.input(ev("move", raw[0], raw[1], false)).place_plan.expect("Plan");
    assert!(!plan.bind, "quer: kein Einbinden");
    assert!(plan.turn, "R: passend drehen ist offen: {plan:?}");
    assert_eq!(plan.hint, "R: passend drehen");
    assert!(exec(&mut w, "tool.place.rotate").ok);
    let plan = w.input(ev("move", raw[0], raw[1], false)).place_plan.expect("Plan");
    assert_eq!(plan.rot, 1);
    assert!(plan.bind, "gedreht passt es: {plan:?}");
    // alle Stellungen: Plan == gesetztes Gerät
    for (rot, mirror) in [(0u8, false), (1, false), (2, false), (3, false), (0, true), (1, true), (2, true), (3, true)] {
        let mut w = open_a3();
        start(&mut w, "schliesser");
        w.tool.place_rot = rot;
        w.tool.place_mirror = mirror;
        w.tool.place_geom = None;
        let at = [FAR[0] + 40.0, FAR[1] + 40.0];
        let plan = w.input(ev("move", at[0], at[1], true)).place_plan.expect("Plan");
        assert_eq!((plan.rot, plan.mirror), (rot, mirror));
        let n0 = count(&w);
        assert!(w.input(ev("down", at[0], at[1], true)).committed.is_some());
        let pins = placed_pins(&w, n0);
        assert_eq!(pins.len(), plan.pins.len());
        for p in &plan.pins {
            assert!(pins.iter().any(|q| close(*q, p.p)), "rot {rot} mirror {mirror}: Anschluss {:?} fehlt in {pins:?}", p.p);
        }
    }
}

/// Spiegeln nach Drehen ist die Stellung „spiegeln, dann Gegendrehung“: R, R, R, dann Spiegeln und wieder Spiegeln ergibt die alte.
#[test]
fn rotate_and_mirror_commands_keep_a_consistent_state() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    assert!(exec(&mut w, "tool.place.rotate").ok);
    assert_eq!((w.tool.place_rot, w.tool.place_mirror), (1, false));
    assert!(exec(&mut w, "tool.place.mirror").ok);
    assert_eq!((w.tool.place_rot, w.tool.place_mirror), (3, true));
    assert!(exec(&mut w, "tool.place.mirror").ok);
    assert_eq!((w.tool.place_rot, w.tool.place_mirror), (1, false));
    // ohne Symbol-Werkzeug: Fehler statt Zustand
    w.input(ev("cancel", 0.0, 0.0, false));
    assert!(!exec(&mut w, "tool.place.rotate").ok);
}

/// Ein dreipoliges Gerät (Motorschutzschalter) auf mehreren Leitungen: jede Leitung mit zwei Anschlüssen des Geräts wird aufgetrennt.
#[test]
fn a_three_pole_device_binds_into_all_wires_under_its_poles() {
    let mut w = open_a3();
    let at0 = [FAR[0] + 700.0, FAR[1]];
    // ein Symbol mit mindestens drei Achsen, auf denen je zwei Anschlüsse liegen (drei Pole)
    let mut found: Option<(Vec<P>, Vec<f64>)> = None;
    let hits: Vec<_> = ["motorschutzschalter", "sicherung 3p", "thermorelais"].iter().flat_map(|q| w.doc.book.search(q, false, 8)).collect();
    for h in hits {
        assert!(exec_arg(&mut w, "tool.place", Some(&h.id)).ok);
        let pins = w.ensure_place_geom().expect("Symbolgeometrie").pins.clone();
        let mut xs: Vec<f64> = pins.iter().map(|p| p[0]).collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        xs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        let axes: Vec<f64> = xs.into_iter().filter(|x| pins.iter().filter(|p| (p[0] - x).abs() < 1e-6).count() >= 2).collect();
        if axes.len() >= 3 {
            found = Some((pins, axes));
            break;
        }
    }
    let (pins, axes) = found.expect("ein Gerät mit drei Polen in der Bibliothek");
    let (ymin, ymax) = pins.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
    let n_wires = axes.len();
    for x in &axes {
        put_line(&mut w, [at0[0] + x, at0[1] + ymin - 50.0], [at0[0] + x, at0[1] + ymax + 50.0]);
    }
    let n0 = count(&w);
    let raw = [at0[0] + 1.5, at0[1] + 1.0];
    let plan = w.input(ev("move", raw[0], raw[1], false)).place_plan.expect("Plan");
    assert_eq!(plan.wires.len(), n_wires, "{plan:?}");
    assert!(plan.hint.contains(&format!("{n_wires} Leitungen")), "{}", plan.hint);
    assert!(w.input(ev("down", raw[0], raw[1], false)).committed.is_some());
    // jede Leitung ist aufgetrennt: ein zusätzliches Stück je Leitung
    let extra = lines(&w).iter().filter(|(i, _)| *i >= n0).count();
    assert_eq!(extra, n_wires, "zweite Stücke");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0, "ein Schritt Rückgängig");
}

/// Löschen eines eingebundenen Geräts schliesst die Leitung wieder, auch beim Ausschneiden; Rückgängig bringt das Gerät zurück.
#[test]
fn deleting_a_bound_device_rejoins_the_wire() {
    for cut in [false, true] {
        let mut w = open_a3();
        start(&mut w, "schliesser");
        let at0 = [FAR[0] + 900.0, FAR[1]];
        let (wi, raw) = wire_through_pins(&mut w, at0, 0.0);
        let whole = line(&w, wi);
        let lines0 = lines(&w);
        assert!(w.input(ev("down", raw[0], raw[1], false)).committed.is_some());
        w.input(ev("cancel", 0.0, 0.0, false));
        assert!(lines(&w).len() > lines0.len(), "aufgetrennt");
        let r = exec(&mut w, if cut { "edit.cut" } else { "mod.delete" });
        assert!(r.ok, "{}", r.message);
        let after = lines(&w);
        assert_eq!(after.len(), lines0.len(), "cut={cut}: die zwei Stücke sind wieder eines: {after:?}");
        let joined = after.iter().find(|(i, _)| *i == wi).expect("Leitung").1;
        let (mut a, mut b) = ([joined[0], joined[1]], [joined[2], joined[3]]);
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        let (mut wa, mut wb) = ([whole[0], whole[1]], [whole[2], whole[3]]);
        if wa > wb {
            std::mem::swap(&mut wa, &mut wb);
        }
        assert!(close(a, wa) && close(b, wb), "cut={cut}: {joined:?} statt {whole:?}");
        // Rückgängig bringt das Gerät samt Auftrennung zurück
        assert!(exec(&mut w, "edit.undo").ok);
        assert!(lines(&w).len() > lines0.len());
    }
}

/// Das Kennzeichen der Vorschau ist das, das das Gerät beim Setzen bekommt.
#[test]
fn the_tag_in_the_preview_is_the_tag_the_device_gets() {
    let mut w = open_a3();
    start(&mut w, "schütz");
    let at = [FAR[0] + 1100.0, FAR[1]];
    let plan = w.input(ev("move", at[0], at[1], false)).place_plan.expect("Plan");
    assert!(!plan.tag.is_empty(), "ein Schütz bekommt ein Kennzeichen");
    assert!(w.input(ev("down", at[0], at[1], false)).committed.is_some());
    let tag = crate::commands::inspect(&w).device.expect("Gerät").tag;
    assert_eq!(tag, plan.tag, "Vorschau und gesetztes Gerät tragen dasselbe Kennzeichen");
}

/// Der Magnet legt einen Anschluss auf ein offenes Leitungsende in der Nähe (Verbindung ohne Auftrennen).
#[test]
fn pins_snap_onto_open_wire_ends() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    let at0 = [FAR[0] + 1300.0, FAR[1]];
    let g = w.ensure_place_geom().expect("Symbolgeometrie");
    let p0 = g.pins[0];
    drop(g);
    // ein Leitungsende genau am ersten Anschluss, die Leitung läuft vom Symbol weg
    let e = [at0[0] + p0[0], at0[1] + p0[1]];
    put_line(&mut w, e, [e[0] + 200.0, e[1] + 200.0]);
    let plan = w.input(ev("move", at0[0] + 2.0, at0[1] + 2.0, false)).place_plan.expect("Plan");
    assert!(plan.pins[0].connected, "{plan:?}");
    assert!(close(plan.pins[0].p, e), "der Anschluss liegt auf dem Leitungsende: {:?} {e:?}", plan.pins[0].p);
    assert!(!plan.bind, "ein Leitungsende trennt nichts auf");
}

/// Verbindungsvorschläge schon in der Vorschau (der Zeiger ruht): dieselben wie die, die nach dem Setzen kommen.
#[test]
fn resting_pointer_previews_the_links_the_click_will_propose() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    let at = [FAR[0] + 1500.0, FAR[1]];
    // ohne Ruhe keine Vorschläge
    let plan = w.input(ev("move", at[0], at[1], false)).place_plan.expect("Plan");
    assert!(plan.auto.is_empty());
    // ein offenes Leitungsende in Flucht mit einem freien Anschluss: weit genug weg, nach oben oder unten
    let st = kxewf::session::default_line_style();
    let mut found = None;
    for dy in [80.0, -80.0] {
        for pin in plan.pins.iter().map(|p| p.p) {
            let t = [pin[0], pin[1] + dy];
            let n = count(&w);
            w.doc.session.as_mut().unwrap().add_line(PAGE, t, [t[0] + 30.0, t[1]], &st);
            w.doc.touch(PAGE);
            let rested = w.input(ev("dwell", at[0], at[1], false)).place_plan.expect("Plan");
            if !rested.auto.is_empty() {
                found = Some(rested);
                break;
            }
            w.doc.session.as_mut().unwrap().doc_mut(PAGE).unwrap().objects.truncate(n);
            w.doc.touch(PAGE);
        }
        if found.is_some() {
            break;
        }
    }
    let rested = found.expect("kein Vorschlag in der Vorschau");
    // eine weitere Bewegung an derselben Stelle behält ihn, eine Bewegung woandershin nicht
    assert_eq!(w.input(ev("move", at[0], at[1], false)).place_plan.unwrap().auto, rested.auto);
    assert!(w.input(ev("move", at[0] + 100.0, at[1], false)).place_plan.unwrap().auto.is_empty());
    // nach dem Klick kommen dieselben Verbindungen vom Autoconnect
    let out = w.input(ev("down", at[0], at[1], false));
    assert!(out.committed.is_some());
    let round = |l: &[[f64; 4]]| -> Vec<[i64; 4]> {
        let mut v: Vec<[i64; 4]> = l.iter().map(|s| [0, 1, 2, 3].map(|k| (s[k] * 100.0).round() as i64)).collect();
        v.sort();
        v
    };
    assert_eq!(round(&out.auto_links), round(&rested.auto), "Vorschau == Vorschläge nach dem Setzen");
}

/// Eine gesperrte Leitung bietet die Vorschau nicht zum Einbinden an, und der Klick trennt sie nicht auf (die Sperre bliebe sonst
/// ohne Leitung zurück). Eine freie Leitung daneben wird weiter aufgetrennt.
#[test]
fn a_locked_wire_is_neither_offered_nor_cut() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    let at0 = [FAR[0] + 2000.0, FAR[1]];
    let (wi, raw) = wire_through_pins(&mut w, at0, 0.0);
    let whole = line(&w, wi);
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    assert_eq!(w.doc.locks.set(PAGE, doc, &[w.doc.id_at(PAGE, wi)], true), 1);
    w.doc.touch(PAGE);
    assert!(w.doc.locked_set(PAGE).contains(&w.doc.id_at(PAGE, wi)));
    let n0 = count(&w);
    let plan = w.input(ev("move", raw[0], raw[1], false)).place_plan.expect("Plan");
    assert!(!plan.bind && plan.wires.is_empty() && plan.gaps.is_empty(), "gesperrt: nichts wird eingebunden: {plan:?}");
    assert!(!plan.hint.contains("bindet"), "{}", plan.hint);
    let out = w.input(ev("down", raw[0], raw[1], false));
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(line(&w, wi), whole, "die gesperrte Leitung bleibt ganz");
    assert!(lines(&w).iter().filter(|(i, _)| *i >= n0).count() == 0, "kein zweites Stück");
    assert!(w.doc.locked_set(PAGE).contains(&w.doc.id_at(PAGE, wi)), "die Sperre findet ihre Leitung noch");
    assert!(!out.message.contains("eingebunden"), "{}", out.message);
}

/// Nach dem Klick bleibt der Plan (und damit das Schattenbild in den echten Farben) stehen, auch bei „up“: nichts fällt auf die
/// einfache Vorschau zurück, bis sich der Zeiger bewegt.
#[test]
fn the_plan_stays_after_the_click_and_the_release() {
    let mut w = open_a3();
    start(&mut w, "schütz");
    let at = [FAR[0] + 2400.0, FAR[1]];
    let before = w.input(ev("move", at[0], at[1], false)).place_plan.expect("Plan");
    let down = w.input(ev("down", at[0], at[1], false));
    assert!(down.committed.is_some());
    let after = down.place_plan.expect("Plan nach dem Klick");
    assert_eq!(after.at, before.at);
    assert_ne!(after.tag, before.tag, "das nächste Gerät bekommt das nächste Kennzeichen: {} und {}", before.tag, after.tag);
    let up = w.input(ev("up", at[0], at[1], false));
    assert!(up.place_plan.is_some() && up.snap.is_some(), "auch Loslassen meldet den Plan");
}

/// Hilfslinien: ein zweites Gerät auf gleicher Höhe wie das erste zeigt die Linie. Liegt das erste neben dem Raster, zieht die
/// Hilfslinie das zweite auf seine Höhe, wenn der Zeiger näher an ihr ist als an der Rasterzeile; steht er an der Rasterzeile,
/// bleibt es dort (beide erreichbar). Der Klick setzt es, wo die Vorschau es zeigt. Alt: keine Hilfslinie.
#[test]
fn guides_show_the_same_height_and_pull_to_an_off_grid_row() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    let (grid, zero) = w.doc.grid_of(PAGE);
    let row = |v: f64, z: f64| z + ((v - z) / grid).round() * grid;
    let base = [row(FAR[0], zero[0]), row(FAR[1], zero[1])];
    // erstes Gerät mit Alt (ohne Fang) 3 pt über der Rasterzeile
    let first = [base[0], base[1] + 3.0];
    let n0 = count(&w);
    w.input(ev("down", first[0], first[1], true));
    let pins1 = placed_pins(&w, n0);
    assert!(!pins1.is_empty());
    // zweites Gerät 200 pt daneben, Zeiger 2,5 pt über der Rasterzeile: näher an der schiefen Reihe, sie zieht es hoch
    let out = w.input(ev("move", base[0] + 200.0, base[1] + 2.5, false));
    let plan = out.place_plan.expect("Plan");
    assert!((plan.at[1] - first[1]).abs() < 1e-6, "auf die Höhe des ersten gezogen: {:?}", plan.at);
    assert!(!out.guides.is_empty(), "Hilfslinie gleiche Höhe");
    let g = out.guides[0];
    assert!((g[1] - g[3]).abs() < 1e-9 && pins1.iter().any(|p| (p[1] - g[1]).abs() < 1e-6), "waagrecht durch einen Anschluss des ersten: {g:?}");
    let n1 = count(&w);
    w.input(ev("down", base[0] + 200.0, base[1] + 2.5, false));
    let pins2 = placed_pins(&w, n1);
    assert!(pins2.iter().any(|p| pins1.iter().any(|q| (q[1] - p[1]).abs() < 1e-6)), "gesetzt auf gleicher Höhe: {pins2:?} / {pins1:?}");
    // Zeiger zwei Rasterweiten neben der schiefen Reihe: ausserhalb des Fangbereichs, das Raster gilt
    let out = w.input(ev("move", base[0] + 300.0, base[1] - 2.0 * grid + 0.5, false));
    assert!((out.place_plan.unwrap().at[1] - (base[1] - 2.0 * grid)).abs() < 1e-6, "ausserhalb des Fangbereichs gilt das Raster");
    // Alt: frei, keine Hilfslinie
    let out = w.input(ev("move", base[0] + 300.0, base[1] + 3.0, true));
    assert!(out.guides.is_empty());
}

/// Ein Anschluss, der schon auf einem Leitungsende liegt, bleibt dort: eine Hilfslinie zieht das Gerät nicht von der Verbindung weg.
#[test]
fn guides_never_pull_a_device_off_a_connection() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    let (grid, zero) = w.doc.grid_of(PAGE);
    let row = |v: f64, z: f64| z + ((v - z) / grid).round() * grid;
    let base = [row(FAR[0], zero[0]), row(FAR[1], zero[1])];
    let rel = w.ensure_place_geom().expect("Geometrie").pins[0];
    // offenes Leitungsende genau an der Stelle des ersten Anschlusses, quer zur Achse nach links weg
    let end = [base[0] + rel[0], base[1] + rel[1]];
    put_line(&mut w, [end[0] - 80.0, end[1]], end);
    // fremdes Gerät 100 pt daneben, 3 pt über der Höhe dieses Anschlusses (schiefe Reihe in Reichweite)
    w.input(ev("down", base[0] + 100.0, base[1] + 3.0, true));
    let out = w.input(ev("move", base[0] + 1.0, base[1] + 2.0, false));
    let plan = out.place_plan.expect("Plan");
    assert!(plan.pins.iter().any(|p| p.connected), "der Anschluss liegt auf dem Leitungsende: {:?}", plan.pins);
    assert!(close(plan.at, base), "nicht weggezogen: {:?} statt {base:?}", plan.at);
}

/// Ein Klick auf ein eingebundenes Gerät nahe seinem Anschluss wählt das Gerät, nicht die Leitung, die dort endet (früher griff
/// der weitere Fang der Leitungen zuerst, und das Gerät liess sich so kaum anfassen).
#[test]
fn click_on_a_bound_device_near_its_pin_selects_the_device() {
    let mut w = open_a3();
    start(&mut w, "schliesser");
    let at0 = [FAR[0] + 100.0, FAR[1]];
    let (_, raw) = wire_through_pins(&mut w, at0, 0.0);
    let n0 = count(&w);
    assert!(w.input(ev("down", raw[0], raw[1], false)).committed.is_some());
    let pins = placed_pins(&w, n0);
    assert!(pins.len() >= 2);
    assert!(exec(&mut w, "tool.select").ok);
    // 2 pt vom Anschluss ins Gerät hinein (die Leitung endet am Anschluss: sie liegt 2 pt weg, das Gerät näher oder gleich)
    let (a, b) = (pins[0], pins[1]);
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let p = [a[0] + (b[0] - a[0]) / len * 2.0, a[1] + (b[1] - a[1]) / len * 2.0];
    let doc_kind = |w: &Workspace, i: usize| w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects[i].raw_kind();
    let hit_dev = {
        let items = w.doc.page_items(PAGE);
        let m = w.doc.session.as_ref().unwrap().model(PAGE).unwrap();
        items
            .iter()
            .any(|it| it.obj.and_then(|o| m.pos_of(o)).is_some_and(|o| o >= n0) && matches!(it.prim, kxewf::draw::Prim::Path { .. }) && crate::base::geometry::prim_dist(&it.prim, p) <= 2.0 + 1e-9)
    };
    if !hit_dev {
        eprintln!("das Symbol zeichnet an dieser Stelle nichts – Test übersprungen");
        return;
    }
    w.input(ev("down", p[0], p[1], false));
    w.input(ev("up", p[0], p[1], false));
    assert!(!w.view.selection().is_empty(), "etwas gewählt");
    assert!(w.sel().iter().all(|i| *i >= n0 && doc_kind(&w, *i) != "Line"), "das Gerät, keine Leitung: {:?}", w.sel().iter().map(|i| doc_kind(&w, *i)).collect::<Vec<_>>());
}
