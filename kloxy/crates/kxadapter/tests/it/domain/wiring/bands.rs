//! The bands of a field feeder on Mehrzweckhalle Nord: the sheet already follows them, a cable moved off its band is found and
//! moved back.

use super::super::sample;
use kxewf::session::Session;
use kxmodel::{ElementId, Sheet, P};
use kxsdk::api::wiring::feeder::{check_bands, snap_line, Bands};

/// Lays following wires straight from the fixed end to the new place.
struct Straight;

impl kxmodel::edit::Router for Straight {
    fn follow<'a>(&'a self, _: &Sheet, _: &[ElementId], _: P, _: f64) -> kxmodel::edit::FollowFn<'a> {
        Box::new(|a, c, _| vec![a, c])
    }
}

#[test]
fn the_sample_sheet_already_follows_the_bands() {
    let (_b, dir) = sample("feldabgang");
    let mut s = Session::open(&dir).unwrap();
    for (n, _) in s.page_list() {
        s.ensure_loaded(n).unwrap();
    }
    let rows = s.model(104).unwrap().terminal_rows();
    let line = rows.first().expect("terminal row").0;
    for (n, _) in s.page_list() {
        let f = check_bands(&s.model(n).unwrap(), &Bands::default());
        assert!(f.is_empty(), "Blatt {n}: {f:#?}");
    }
    assert_eq!(snap_line(&s.model(104).unwrap(), [500.0, line - 14.0]), line);
    assert_eq!(snap_line(&s.model(104).unwrap(), [500.0, line + 86.0]), line + 86.0, "weiter als 60 pt: keine Reihe in der Nähe");
}

#[test]
fn a_cable_off_its_band_is_found_and_moved_back() {
    let (_b, dir) = sample("feldabgang-fix");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(104).unwrap();
    let m = s.model(104).unwrap();
    let mut devs: Vec<_> = m.of_class(kxmodel::Class::Cable).collect();
    devs.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    let left = devs[0].at[0];
    devs.retain(|d| d.at[0] - left <= 60.0);
    assert!(devs.len() >= 3, "multi-core cable");
    for d in devs {
        s.move_with_wires(104, &d.members, [0.0, -10.0], &|p, q, _| vec![p, q], false);
    }
    let f = check_bands(&s.model(104).unwrap(), &Bands::default());
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(f[0].text.contains("50 pt statt 40 pt"), "{}", f[0].text);
    let fixes = kxsdk::api::standard::drawing::StdFix::Moves { page: 104, moves: f[0].moves.clone() };
    s.router = Some(std::sync::Arc::new(Straight));
    kxsdk::api::standard::drawing::apply_looks_and_moves(&mut s, &[fixes], false);
    assert!(check_bands(&s.model(104).unwrap(), &Bands::default()).is_empty());
}
