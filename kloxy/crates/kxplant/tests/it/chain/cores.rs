//! Which cores of a field device go to the rails and which to the PLC box, and the device letter.

use kxplant::chain::{channel_kind, device_letter, is_supply, rail_cores, signal_cores, supply_of, Supply};

#[test]
fn letters_from_sign_and_name() {
    assert_eq!(device_letter("KTB002", ""), Some('B'));
    assert_eq!(device_letter("S3Y016", "Luftklappe oben"), Some('Y'));
    assert_eq!(device_letter("S3M016", "Ventilator rechts"), Some('M'));
    assert_eq!(device_letter("FHP006", "Umwälzpumpe"), Some('M'));
    assert_eq!(device_letter("", "Temp oben"), Some('B'));
    assert_eq!(device_letter("", "Rechenwerk"), None);
}

#[test]
fn signal_core_goes_to_the_box() {
    let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // 3-wire sensor as in the reference project: only AOU1 to the box, UB+ and GND to the rails
    assert_eq!(signal_cores(&n(&["UB+", "GND", "AOU1"]), &[230.0, 250.0, 270.0], 2), vec![270.0]);
    assert_eq!(rail_cores(&n(&["UB+", "GND", "AOU1"])), vec![(0, Supply::Plus), (1, Supply::Minus)]);
    // 2-wire sensor at a box with two terminals: both cores, none to the rail
    assert_eq!(signal_cores(&n(&["1", "2"]), &[100.0, 120.0], 2), vec![100.0, 120.0]);
    assert_eq!(signal_cores(&n(&["1", "2"]), &[100.0, 120.0], 1), vec![120.0]);
    // library sensor: B and M 40 pt apart, M still to terminal 1; the signal always to terminal 0
    assert_eq!(signal_cores(&n(&["B", "M"]), &[100.0, 140.0], 2), vec![100.0, 140.0]);
    assert_eq!(signal_cores(&n(&["M", "B"]), &[100.0, 120.0], 2), vec![120.0, 100.0]);
    // passive sensor B/M: M is the reference of the signal
    assert_eq!(signal_cores(&n(&["B", "M"]), &[100.0, 120.0], 2), vec![100.0, 120.0]);
    assert_eq!(signal_cores(&n(&["B", "M"]), &[100.0, 120.0], 1), vec![100.0]);
    assert!(rail_cores(&n(&["B", "M"])).is_empty());
    // 24 V actuator (Belimo G, G0, Y): signal Y, G and G0 to the rails
    assert_eq!(signal_cores(&n(&["G", "G0", "Y"]), &[0.0, 20.0, 40.0], 1), vec![40.0]);
    assert_eq!(rail_cores(&n(&["G", "G0", "Y"])), vec![(0, Supply::Plus), (1, Supply::Minus)]);
    // 0–10 V actuator of the company library (G0, G, Y)
    assert_eq!(signal_cores(&n(&["G0", "G", "Y"]), &[0.0, 20.0, 40.0], 1), vec![40.0]);
    assert_eq!(rail_cores(&n(&["G0", "G", "Y"])), vec![(0, Supply::Minus), (1, Supply::Plus)]);
    // motor: no signal core, PE to the rail
    assert!(signal_cores(&n(&["U1", "V1", "W1", "PE"]), &[0.0, 20.0, 40.0, 60.0], 1).is_empty());
    assert_eq!(rail_cores(&n(&["U1", "V1", "W1", "PE"])), vec![(3, Supply::PE)]);
    assert!(is_supply("UB+") && is_supply("gnd") && is_supply("PE") && !is_supply("AOU1") && !is_supply("Y"));
    // potential of the rails at the reference
    assert_eq!(supply_of("55F5/4/+"), Some(Supply::Plus));
    assert_eq!(supply_of("55F5/-"), Some(Supply::Minus));
    assert_eq!(supply_of("-X0:L1"), Some(Supply::L));
    assert_eq!(supply_of("1/0"), None);
    assert_eq!((channel_kind('B'), channel_kind('Y'), channel_kind('M')), ("AI", "AO", "DO"));
}

#[test]
fn pick_channel_without_cards_finds_nothing() {
    let nat = kxewf::session::plcnative::NativePlc::default();
    assert_eq!(kxplant::chain::pick_channel(&nat, "AI", "L01.TF11", 1, "", None).unwrap(), None);
    assert!(kxplant::chain::pick_channel(&nat, "AI", "", 1, "", Some("AS1.Slot00.AI00")).unwrap_err().contains("gibt es nicht"));
}
