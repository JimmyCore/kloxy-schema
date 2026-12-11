//! Guides while placing and moving, the snap kind and the tracking.

use super::hilfe::*;

/// Guides while placing: how often and how long? On sheet 102 at grid spots between the devices.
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
    // intended: the guides snap strongly and reach over the whole sheet (motor below, fuse above); all that is checked
    // is that they are horizontal or vertical and not longer than the sheet
    assert!(longest <= 2000.0, "Hilfslinie länger als ein Blatt ({longest:.0} pt, {with}/{total} Stellen, {long} über 400 pt)");
}

/// Move tool: base point and target point snapped; the guides still pull the vector away from the target point.
#[test]
fn move_tool_vector_is_changed_by_guides() {
    let (mut w, _p) = open("b17");
    // first device 3 pt off the grid (Alt), second on the grid beside it
    start_place(&mut w, "schliesser");
    w.input(InputEv { alt: true, ..ev("down", FAR[0], FAR[1] + 3.0) });
    w.input(ev("down", FAR[0] + 300.0, FAR[1] - 200.0));
    let sel = w.sel();
    let pins0 = pins_in(&w, &sel);
    exec(&mut w, "tool.select");
    w.select(PAGE, sel.clone());
    assert!(exec(&mut w, "mod.move").ok);
    // base point: a pin; target: 200 up onto the grid point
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
    let grid = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().header().grid;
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

/// Snap track: the pointer is pulled onto the axis of the start point; the view command switches it off.
#[test]
fn snap_track_pulls_pointer_onto_axis_of_start_point() {
    let (mut w, _p) = open("track");
    assert!(exec(&mut w, "tool.line").ok);
    let start = w.input(ev("down", 100.0, 100.0)).snap.unwrap();
    // pointer almost level with the start point, snap off the grid: the track pulls it to the start height
    w.set_grid_snap(false);
    // find a place without a connection nearby
    let x = (0..40).map(|k| 130.0 + k as f64 * 7.0).find(|x| w.input(ev("move", *x, start[1] + 2.0)).snap.map(|p| p[1]) == Some(start[1])).expect("no free place");
    let out = w.input(ev("move", x, start[1] + 2.0));
    assert!(!out.tracks.is_empty());
    // track off: the pointer stays where it is
    assert!(exec(&mut w, "view.track").ok);
    let out = w.input(ev("move", x, start[1] + 2.0));
    assert_eq!(out.snap.map(|p| p[1]), Some(start[1] + 2.0));
    assert!(out.tracks.is_empty());
    assert!(!w.flags().track);
}

#[test]
fn input_reports_the_kind_of_the_snap_point() {
    use kxcore::snap::SnapKind;
    let (mut w, _p) = open("snapkind");
    assert!(exec(&mut w, "tool.line").ok);
    // grid: far from everything
    w.set_grid_snap(true);
    let out = w.input(ev("move", -4000.0, -4000.0));
    assert!(out.snap.is_some());
    assert_eq!(out.snap_kind, Some(SnapKind::Grid));
    // without grid: free
    w.set_grid_snap(false);
    let out = w.input(ev("move", -4000.5, -4000.5));
    assert_eq!(out.snap_kind, Some(SnapKind::Free));
    // at a connection
    w.set_grid_snap(true);
    let pin = w.doc.pin_marks(PAGE).into_iter().next().expect("pin").0;
    let out = w.input(ev("move", pin[0] + 0.4, pin[1] - 0.3));
    assert_eq!(out.snap, Some(pin));
    assert_eq!(out.snap_kind, Some(SnapKind::Pin));
    // tool without a snap point: no kind
    assert!(exec(&mut w, "tool.select").ok);
    let out = w.input(ev("move", -4000.0, -4000.0));
    assert!(out.snap.is_none() && out.snap_kind.is_none());
    // in the answer as text: lower case
    let json = serde_json::to_string(&w.input(ev("move", 1.0, 1.0))).unwrap();
    assert!(json.contains("\"snap_kind\":null"), "{json}");
}
