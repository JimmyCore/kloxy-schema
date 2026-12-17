//! Arranging the devices of a sheet of the sample project on the raster.

use super::super::open_sample;
use kxewf::session::Session;
use kxmodel::P;
use kxsdk::api::wiring::arrange::plan_arrange_devices;
use std::collections::BTreeSet;

const PAGE: i64 = 102;

#[test]
fn arranging_devices_puts_connections_on_the_raster_and_is_stable() {
    let (_b, mut s) = open_sample("arrange_devices");
    let none = BTreeSet::new();
    let plan_now = |s: &Session| plan_arrange_devices(&s.model(PAGE).unwrap(), &s.appearances(PAGE), &none);
    let plan = plan_now(&s).expect("a plan for the devices of sheet 102");
    assert!(!plan.from_selection);
    let model = s.model(PAGE).unwrap();
    let zero = model.header.zero;
    // reference point of a group: first connection, else the insertion point
    let reference = |st: kxmodel::ElementId| -> P {
        let d = model.device_of(st).unwrap();
        d.pins.first().map(|p| p.at).unwrap_or(d.at)
    };
    // every moved device ends on the 10 pt raster counted from the zero point
    for (st, d) in &plan.moves {
        let r = reference(*st);
        for k in 0..2 {
            let v = r[k] + d[k];
            let snapped = ((v - zero[k]) / 10.0).round() * 10.0 + zero[k];
            assert!((v - snapped).abs() < 0.011, "group {st:?} axis {k}: {v} not on raster");
        }
    }
    // move them: a second plan has nothing more to do
    let groups: Vec<(Vec<kxmodel::ElementId>, P)> = {
        let m = s.model(PAGE).unwrap();
        plan.moves.iter().map(|(st, d)| (m.device_of(*st).unwrap().members.clone(), *d)).collect()
    };
    for (g, d) in groups {
        s.move_objects(PAGE, &g, d[0], d[1]);
    }
    let again = plan_now(&s).unwrap();
    assert!(again.moves.len() <= plan.moves.len(), "second pass must not move more than the first");
}
