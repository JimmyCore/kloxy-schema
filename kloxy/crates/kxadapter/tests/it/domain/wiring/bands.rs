//! The bands of a field feeder on Schema_A3: the sheet already follows them, a cable moved off its band is found and
//! moved back.

use super::super::setup_a3;
use kxewf::session::Session;
use kxmodel::{ElementId, Sheet, P};
use kxsdk::wiring::feeder::{check_bands, snap_line, Bands};

/// Lays following wires straight from the fixed end to the new place.
struct Straight;

impl kxmodel::edit::Router for Straight {
    fn follow<'a>(&'a self, _: &Sheet, _: &[ElementId], _: P, _: f64) -> kxmodel::edit::FollowFn<'a> {
        Box::new(|a, c, _| vec![a, c])
    }
}

#[test]
fn the_sample_sheet_already_follows_the_bands() {
    let (_b, dir) = setup_a3("feldabgang");
    let mut s = Session::open(&dir).unwrap();
    for (n, _) in s.page_list() {
        s.ensure_loaded(n).unwrap();
    }
    let rows = s.model(11).unwrap().terminal_rows();
    assert_eq!(rows[0].0, 454.0, "Klemmen von Blatt 11");
    for (n, _) in s.page_list() {
        let f = check_bands(&s.model(n).unwrap(), &Bands::default());
        assert!(f.is_empty(), "Blatt {n}: {f:#?}");
    }
    // the row at 454 has two groups of 4 terminals: a new terminal line at 440 snaps there
    assert_eq!(snap_line(&s.model(11).unwrap(), [500.0, 440.0]), 454.0);
    assert_eq!(snap_line(&s.model(11).unwrap(), [500.0, 540.0]), 540.0, "weiter als 60 pt: keine Reihe in der Nähe");
}

#[test]
fn a_cable_off_its_band_is_found_and_moved_back() {
    let (_b, dir) = setup_a3("feldabgang-fix");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    // move the cable -W2 (parts at x 320 … 380, y 414) 10 pt down
    let m = s.model(11).unwrap();
    let devs: Vec<_> = m.of_class(kxmodel::Class::Cable).filter(|d| d.at[0] < 400.0).collect();
    assert_eq!(devs.len(), 4, "Kabel und drei Adern");
    for d in devs {
        s.move_with_wires(11, &d.members, [0.0, -10.0], &|p, q, _| vec![p, q], false);
    }
    let f = check_bands(&s.model(11).unwrap(), &Bands::default());
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(f[0].text.contains("50 pt statt 40 pt"), "{}", f[0].text);
    let fixes = kxsdk::standard::drawing::StdFix::Moves { page: 11, moves: f[0].moves.clone() };
    s.router = Some(std::sync::Arc::new(Straight));
    kxsdk::standard::drawing::apply_looks_and_moves(&mut s, &[fixes], false);
    assert!(check_bands(&s.model(11).unwrap(), &Bands::default()).is_empty());
}
