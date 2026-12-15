//! Hits through the grid per sheet: click, hover and "device nearby" search buckets instead of all primitives and
//! find the same. On the sample project Mehrzweckhalle Nord (own project).

use super::hilfe::*;
use kxcore::geometry::{hit, hit_near, item_grid, near, prim_dist};
use kxcore::Workspace;
use std::path::PathBuf;

fn demo() -> (Workspace, PathBuf) {
    let dir = std::env::temp_dir().join(format!("kxcore-treffer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    kxtest::copy_dir(&kxtest::mehrzweckhalle(), &dir.join("Mehrzweckhalle_Nord.ewf"));
    let w = Workspace::open_ewf(&dir.join("Mehrzweckhalle_Nord.ewf")); // needs the EWF session: the tool tests address objects by their place in the sheet file
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, dir)
}

/// Fixed-seed randomness (xorshift): every run checks the same pointers.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[test]
fn hits_through_the_grid_are_the_hits_of_the_full_search() {
    let (mut w, dir) = demo();
    let pages: Vec<i64> = w.doc.page_nums().into_iter().collect();
    let mut r = Rng(0x9E3779B97F4A7C15);
    let (mut probes, mut found) = (0, 0);
    for page in pages {
        w.doc.session.as_mut().unwrap().ensure_loaded(page).unwrap();
        let items = w.doc.page_items(page);
        let grid = item_grid(&items);
        let paper = w.doc.session.as_ref().unwrap().doc(page).unwrap().header().paper;
        let anchors: Vec<[f64; 2]> = items.iter().filter(|it| it.obj.is_some()).map(|it| kxsdk::geom::prim_bbox(&it.prim)).filter(|b| b.iter().all(|v| v.is_finite())).map(|b| [b[0], b[1]]).collect();
        for k in 0..300 {
            let p = if k % 3 == 0 || anchors.is_empty() {
                [paper[0] + r.next() * paper[2], paper[1] + r.next() * paper[3]]
            } else {
                let a = anchors[(r.next() * anchors.len() as f64) as usize % anchors.len()];
                [a[0] + (r.next() - 0.5) * 10.0, a[1] + (r.next() - 0.5) * 10.0]
            };
            let tol = [0.5, 3.0, 12.0][k % 3];
            // also with a filter like the click (only every second object allowed): same order, same object
            let odd = |o: kxmodel::ElementId| o.as_u32() % 2 == 1;
            assert_eq!(hit(&items, p, tol, |_| true), hit_near(&items, &grid, p, tol, |_| true), "Blatt {page}, Zeiger {p:?}, Toleranz {tol}");
            assert_eq!(hit(&items, p, tol, odd), hit_near(&items, &grid, p, tol, odd), "Blatt {page}, Zeiger {p:?}, nur ungerade");
            // the grid names every primitive in reach
            let within = items.iter().filter(|it| it.obj.is_some() && prim_dist(&it.prim, p) <= tol).count();
            assert_eq!(near(&items, &grid, p, tol).filter(|it| prim_dist(&it.prim, p) <= tol).count(), within, "Blatt {page}, Zeiger {p:?}");
            probes += 1;
            found += usize::from(hit(&items, p, tol, |_| true).is_some());
        }
    }
    assert!(found * 4 > probes, "die Zeiger treffen oft genug etwas ({found} von {probes})");
    let _ = std::fs::remove_dir_all(dir);
}

/// Hovering a stub that ends on a rail without a dot: only the stub, and its end on the rail is open (a T without a
/// dot is not connected), like in the nets.
#[test]
fn hover_t_without_dot() {
    let (mut w, _p) = open("p8");
    put_line(&mut w, [6000.0, 6004.0], [6200.0, 6004.0]);
    put_line(&mut w, [6100.0, 6004.0], [6100.0, 6104.0]);
    let out = w.input(ev("move", 6100.0, 6054.0));
    assert_eq!(out.hover.len(), 1, "{:?}", out.hover);
    let marks: Vec<(P, String)> = out.hover_marks.iter().map(|m| (m.p, m.kind.to_string())).collect();
    assert_eq!(marks, vec![([6100.0, 6004.0], "end_open".to_string()), ([6100.0, 6104.0], "end_open".to_string())]);
    assert!(out.hover_text.as_deref().is_some_and(|t| t.ends_with("offenes Ende")), "{:?}", out.hover_text);
    // with a dot the T is connected
    w.doc.session.as_mut().unwrap().add_point(PAGE, [6100.0, 6004.0]).expect("dot");
    w.doc.touch(PAGE);
    let out = w.input(ev("move", 6100.0, 6055.0));
    let marks: Vec<(P, String)> = out.hover_marks.iter().map(|m| (m.p, m.kind.to_string())).collect();
    assert_eq!(marks, vec![([6100.0, 6004.0], "end_joined".to_string()), ([6100.0, 6104.0], "end_open".to_string())]);
}
