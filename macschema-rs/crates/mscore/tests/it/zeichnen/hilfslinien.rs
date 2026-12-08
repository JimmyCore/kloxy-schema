//! Guides while placing and moving.

use super::hilfe::*;

/// Hilfslinien beim Setzen: wie oft und wie lang? Auf Blatt 12 an Rasterstellen zwischen den Geräten.
#[test]
fn guides_while_placing_are_everywhere_and_long() {
    let (mut w, _p) = open("b14");
    start_place(&mut w, "schliesser");
    let (mut with, mut total, mut longest, mut long) = (0, 0, 0.0f64, 0);
    for gx in 0..30 {
        for gy in 0..20 {
            let p = [100.0 + gx as f64 * 50.0 + 2.0, 150.0 + gy as f64 * 45.0 - 1.0];
            let out = w.input(ev("move", p[0], p[1]));
            total += 1;
            if !out.guides.is_empty() {
                with += 1;
            }
            for g in &out.guides {
                assert!((g[0] - g[2]).abs() < 1e-9 || (g[1] - g[3]).abs() < 1e-9, "Hilfslinie schräg: {g:?}");
                let l = ((g[2] - g[0]).powi(2) + (g[3] - g[1]).powi(2)).sqrt();
                longest = longest.max(l);
                if l > 400.0 {
                    long += 1;
                }
            }
        }
    }
    eprintln!("Hilfslinien an {with} von {total} Stellen, längste {longest:.0} pt, {long} länger als 400 pt");
    // seit 2026-11-27 gewollt (Nutzer: „zu fein“): die Hilfslinien rasten kräftig ein und reichen übers ganze Blatt (Motor unten,
    // Sicherung oben); geprüft wird nur noch, dass sie waagrecht oder senkrecht sind und nicht länger als das Blatt
    assert!(longest <= 2000.0, "Hilfslinie länger als ein Blatt ({longest:.0} pt, {with}/{total} Stellen, {long} über 400 pt)");
}

/// Verschieben-Werkzeug: Basispunkt und Zielpunkt gefangen; die Hilfslinien ziehen den Versatz trotzdem vom Zielpunkt weg.
#[test]
fn move_tool_vector_is_changed_by_guides() {
    let (mut w, _p) = open("b17");
    // erstes Gerät 3 pt neben dem Raster (Alt), zweites auf dem Raster daneben
    start_place(&mut w, "schliesser");
    w.input(InputEv { alt: true, ..ev("down", FAR[0], FAR[1] + 3.0) });
    w.input(ev("down", FAR[0] + 300.0, FAR[1] - 200.0));
    let sel = w.sel();
    let pins0 = pins_in(&w, &sel);
    exec(&mut w, "tool.select");
    w.select(PAGE, sel.clone());
    assert!(exec(&mut w, "mod.move").ok);
    // Basispunkt: ein Anschluss; Ziel: 200 nach oben auf den Rasterpunkt
    let base = pins0[0];
    let target = [base[0], base[1] + 200.0];
    w.input(ev("move", base[0], base[1]));
    w.input(ev("down", base[0], base[1]));
    w.input(ev("move", target[0], target[1]));
    w.input(ev("down", target[0], target[1]));
    let pins1 = pins_in(&w, &w.sel());
    let d = [pins1[0][0] - pins0[0][0], pins1[0][1] - pins0[0][1]];
    eprintln!("Versatz {d:?} (geklickt [0, 200])");
    assert!(near(d, [0.0, 200.0], 1e-6), "Versatz {d:?} statt Basis->Ziel [0, 200]");
}

/// Dragging a device next to the flight of another pin: close to the flight the guide wins, from 0.8 grid steps on the
/// pin stops one grid step beside it.
#[test]
fn grid_step_beside_a_flight() {
    let (mut w, _p) = open("beside");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let b = place_at(&mut w, [FAR[0] + 200.0, FAR[1] + 300.0]);
    exec(&mut w, "tool.select");
    let pa = pins_in(&w, &a);
    let pb = pins_in(&w, &b);
    let grid = w.session.as_ref().unwrap().doc(PAGE).unwrap().header().grid;
    assert!(grid > 0.0);
    let grab = pb[0];
    w.select(PAGE, b.clone());
    w.input(ev("down", grab[0], grab[1]));
    let mut reached = vec![];
    for k in [0.6, 0.8, 1.0, 1.2, 1.4] {
        let want_x = pa[0][0] + grid * k;
        let o = w.input(ev("move", grab[0] + (want_x - pb[0][0]), grab[1]));
        let d = o.drag.as_ref().map(|d| d.d).unwrap_or([0.0, 0.0]);
        reached.push(pb[0][0] + d[0] - pa[0][0]);
    }
    w.input(ev("up", 0.0, 0.0));
    assert_eq!(reached[0], 0.0, "{reached:?}");
    assert!(reached[1..].iter().all(|x| (x - grid).abs() < 0.01), "{reached:?}");
}
