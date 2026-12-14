//! Sheet layout findings: a field device above the terminal line is a warning, never a refusal.

use kxcore::{exec, exec_arg, Workspace};
use kxmodel::{ElementId, Placement, Role};

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("layout-{tag}"));
    let w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, p)
}

fn layout_warnings(w: &mut Workspace) -> Vec<kxplant::lists::Problem> {
    w.doc.problems().into_iter().filter(|p| p.source == "Blattaufbau").collect()
}

/// A field device hanging below the terminal line in the column of one of its terminals: page, device, line height.
fn field_device_below_the_line(w: &mut Workspace) -> (i64, Placement, f64) {
    let ix = w.doc.session.as_ref().unwrap().index();
    for (page, m) in ix.sheets() {
        let rows = m.terminal_rows();
        let Some((k, xs)) = rows.iter().max_by_key(|r| r.1.len()).filter(|r| r.1.len() >= 2) else { continue };
        let hit = m.devices.iter().find(|d| d.role == Role::Main && d.class.is_field() && d.at[1] < *k && d.pins.iter().any(|p| xs.iter().any(|x| (x - p.at[0]).abs() < 0.5)));
        if let Some(d) = hit {
            return (page, d.clone(), *k);
        }
    }
    panic!("the sample project has no field device below a terminal line");
}

fn device_at(w: &Workspace, page: i64, id: ElementId) -> [f64; 2] {
    w.doc.session.as_ref().unwrap().model(page).unwrap().devices.iter().find(|d| d.id == id).map(|d| d.at).expect("device still there")
}

#[test]
fn a_field_device_moved_above_the_terminal_line_is_warned_not_refused() {
    let (mut w, _p) = open("above");
    assert!(layout_warnings(&mut w).is_empty(), "the sample project is drawn correctly: {:#?}", layout_warnings(&mut w));
    let (page, dev, k) = field_device_below_the_line(&mut w);
    let at0 = dev.at;
    // one step up tells the grid, then up until every pin is clearly above the line
    w.select_ids(page, dev.members.clone());
    let r = exec_arg(&mut w, "edit.nudge", Some("dy=1"));
    assert!(r.ok, "{}", r.message);
    let grid = device_at(&w, page, dev.id)[1] - at0[1];
    assert!(grid > 0.0, "the device moved up");
    let low = dev.pins.iter().map(|p| p.at[1]).fold(at0[1], f64::min) + grid;
    let steps = ((k - low) / grid).floor() + 4.0;
    let r = exec_arg(&mut w, "edit.nudge", Some(&format!("dy={steps}")));
    assert!(r.ok, "moving a field device above the line is allowed: {}", r.message);
    assert!(device_at(&w, page, dev.id)[1] > k);

    let found = layout_warnings(&mut w);
    assert_eq!(found.len(), 1, "{found:#?}");
    let f = &found[0];
    assert_eq!((f.severity, f.page), ("warnung", page));
    assert_eq!(f.objs, vec![dev.symbol]);
    assert!(f.text.contains(&dev.tag()) && f.text.contains("über der Klemmenlinie"), "{}", f.text);

    // back down (quick nudges on one selection may be one step): the warning is gone
    for _ in 0..2 {
        if device_at(&w, page, dev.id) != at0 {
            assert!(exec(&mut w, "edit.undo").ok);
        }
    }
    assert_eq!(device_at(&w, page, dev.id), at0);
    assert!(layout_warnings(&mut w).is_empty());
}
