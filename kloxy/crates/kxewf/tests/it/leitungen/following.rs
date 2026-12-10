//! Wires that follow a move: the plan from the model is the plan from the sheet.

use kxewf::session::Session;
use kxmodel::follow::{plan_move, Fabric};
use std::collections::HashSet;

#[test]
fn the_model_plans_the_same_following_wires_as_the_sheet() {
    let p = kxtest::Projekt::mehrzweckhalle("following");
    let mut s = Session::open(p.path()).expect("sample project");
    let route = |a: [f64; 2], c: [f64; 2], _: bool| vec![a, [c[0], a[1]], c];
    let mut planned = 0;
    for num in s.page_nums() {
        s.ensure_loaded(num).unwrap();
        let m = s.model(num).unwrap();
        let fabric = Fabric::of(&m);
        let groups = m.devices.iter().map(|d| d.members.clone()).chain(m.wires.iter().map(|w| vec![w.id]));
        for ids in groups {
            for d in [[20.0, 0.0], [0.0, -30.0]] {
                let sheet = s.plan_move_attached(num, &ids, d, &route);
                let set: HashSet<_> = ids.iter().copied().collect();
                assert_eq!(plan_move(&fabric, &set, d, &route), sheet, "moving {ids:?} by {d:?} on sheet {num}");
                planned += usize::from(sheet != Default::default());
            }
        }
    }
    assert!(planned > 50, "moves with following wires: {planned}");
}
