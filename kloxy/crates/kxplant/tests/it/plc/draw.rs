//! Drawing the PLC: the station and slot a card page goes to, the supply of a card and which box a channel needs.

use kxplant::plc::draw::{next_slot, station_of, supply, swap_for, Supply};
use kxplant::plc::native::Derived;
use kxplc::{Catalog, PlcProject, Station};
use kxsdk::api::library::plc as ps;

fn two_stations() -> Derived {
    let st = |id: u32, tag: &str| Station { id, tag: tag.into(), family: "saia.pcd2".into(), head: "PCD2.M4560".into(), ..Default::default() };
    Derived { proj: PlcProject { stations: vec![st(1, "-A1"), st(2, "-A2")] }, ..Default::default() }
}

#[test]
fn the_station_is_named_by_number_or_tag_or_is_the_only_one() {
    assert_eq!(station_of(None, None), Ok(1), "no station yet: the first");
    let d = two_stations();
    assert_eq!(station_of(Some(&d), Some("AS2")), Ok(2));
    assert_eq!(station_of(Some(&d), Some("2")), Ok(2));
    assert_eq!(station_of(Some(&d), Some("-A2")), Ok(2));
    assert!(station_of(Some(&d), None).unwrap_err().contains("Station angeben"));
    assert!(station_of(Some(&d), Some("-A9")).unwrap_err().contains("gibt es nicht"));
}

#[test]
fn the_next_slot_is_the_first_free_one_of_the_station() {
    let cat = Catalog::bundled();
    let mut d = two_stations();
    let first = next_slot(cat, Some(&d), 1);
    d.cards.insert((1, first), "990".into());
    let second = next_slot(cat, Some(&d), 1);
    assert_ne!(first, second);
    assert_eq!(next_slot(cat, None, 1), 0, "without data: slot 0");
}

#[test]
fn a_card_gets_rails_and_a_wire_per_supply_terminal() {
    let frame = [0.0, 0.0, 4000.0, 2800.0];
    assert_eq!(supply(&[("COM".into(), [100.0, 500.0])], frame), Supply::default(), "no + and −: no supply");
    // "+" to L+, "−" to M, the inputs' "L" to "−"
    let pins = vec![("+".to_string(), [100.0, 500.0]), ("−".to_string(), [200.0, 500.0]), ("L".to_string(), [300.0, 500.0])];
    let s = supply(&pins, frame);
    assert_eq!(s.rails, vec![("L+", 420.0), ("M", 300.0)]);
    assert_eq!(s.x, [40.0, 3960.0]);
    assert_eq!(s.wires, vec![([100.0, 500.0], [100.0, 420.0]), ([200.0, 500.0], [200.0, 300.0]), ([300.0, 500.0], [300.0, 470.0]), ([300.0, 470.0], [200.0, 470.0])]);
}

#[test]
fn a_box_is_swapped_only_for_another_terminal_count() {
    assert_eq!(swap_for(ps::BOX_ONE, 1), None);
    assert_eq!(swap_for(ps::BOX_ONE, 2), Some(ps::BOX_TWO));
    assert_eq!(swap_for(ps::BOX_TWO, 3), Some(ps::BOX_CHANGEOVER));
    assert_eq!(swap_for("SPB003", 1), Some(ps::BOX_ONE), "an old box becomes the I/O box");
    assert_eq!(swap_for("XYZ001", 2), None, "a box of another library stays");
}
