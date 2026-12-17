//! Rails and strips read from the sheets of the twin of the sample project.

use kxmodel::edit::{Book, Store};
use kxsdk::api::wiring::rails::{rail_geometry, rails_of, strip_context};

fn twin(tag: &str) -> (kxkxp::store::Project, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("domain-{tag}"));
    let k = kxadapter::ewf::open_twin(p.path(), None).expect("the twin of the sample project").project;
    (k, p)
}

#[test]
fn sample_sheet_rails_and_strips_are_read_without_trouble() {
    let (mut k, _p) = twin("kits-sheet");
    let sheet = k.open_sheet(102).expect("sheet 102");
    let m = k.sheet(sheet).expect("model");
    let rails = rails_of(&m);
    // sorted from top to bottom
    assert!(rails.windows(2).all(|w| w[0].y >= w[1].y));
    assert!(rails.iter().all(|r| r.x0 <= r.x1 && !r.name.is_empty()));
    // a terminal to the left on the same height continues its strip
    let t = m.of_class(kxmodel::Class::Terminal).next().expect("a terminal on sheet 102");
    let pt = t.at;
    let (left, _) = strip_context(&m, [pt[0] + 100.0, pt[1]]);
    assert!(left, "terminal at {pt:?} is left of a point 100 pt to its right");
}

#[test]
fn rails_continue_over_junctions_in_the_sample() {
    let (mut k, _p) = twin("kits-junctions");
    let sheet = k.open_sheet(102).expect("sheet 102");
    let rails = rails_of(&k.sheet(sheet).expect("model"));
    assert!(!rails.is_empty());
    // the rail is split at every junction: still one rail across the sheet
    // (N on this sheet really is a short piece that bends down)
    let l1 = rails.iter().find(|r| r.name == "L1").unwrap();
    assert!(l1.x1 - l1.x0 > 1000.0, "L1 only {}..{}", l1.x0, l1.x1);
    // and the next sheet takes that length for new rails
    let (x0, x1, _) = rail_geometry(&mut k, 13);
    assert!(x1 - x0 > 1000.0, "{x0}..{x1}");
}

#[test]
fn rail_geometry_falls_back_to_the_drawing_frame() {
    let (mut k, _p) = twin("kits-geometry");
    let (x0, x1, y) = rail_geometry(&mut k, 11);
    assert!(x0 < x1 && y > 0.0, "{x0} {x1} {y}");
}
