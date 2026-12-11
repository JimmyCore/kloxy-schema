//! Attributes of the sheet model read from EWF: what EWF stores, what follows by rule, what is estimated, and what
//! stays empty because EWF cannot store it.

use kxewf::session::Session;
use kxmodel::{CableAttrs, Class, ConductorAttrs, CoreColor, IoClass, Known, Origin, PotentialKind, Role, SheetKind, Signal, TerminalKind};
use std::collections::HashMap;

fn open() -> (Session, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle("sheet-attrs");
    let mut s = Session::open(p.path()).expect("sample project");
    let pages: Vec<i64> = s.page_list().iter().map(|x| x.0).collect();
    for n in pages {
        s.ensure_loaded(n).unwrap();
    }
    (s, p)
}

#[test]
fn sheet_kind_and_terminal_line_are_estimated_from_ewf() {
    let (s, _p) = open();
    let principle = s.model(100).unwrap();
    assert_eq!((principle.kind.value, principle.kind.origin), (SheetKind::Principle, Origin::Estimated));
    assert!(s.is_principle_sheet(100));

    let field = s.model(104).unwrap();
    assert_eq!((field.kind.value, field.kind.origin), (SheetKind::Electrical, Origin::Estimated));
    let line = field.terminal_line.expect("sheet 104 has terminal strips");
    assert_eq!(line.origin, Origin::Estimated);
    // the line is the row of the strips -104X2 and -104X4
    let strip_y: Vec<f64> = field.devices.iter().filter(|d| d.tag().starts_with("-104X")).map(|d| d.at[1]).collect();
    assert!(!strip_y.is_empty() && strip_y.iter().all(|y| (y - line.value).abs() < 0.5), "{strip_y:?} vs {}", line.value);
    assert!(field.terminal_line_xs().len() >= 2);

    assert!(s.model(1).unwrap().terminal_line.is_none(), "the cover sheet has no terminals");
}

#[test]
fn bands_below_the_terminal_line_are_estimated_from_the_drawing() {
    let (s, _p) = open();
    let field = s.model(104).unwrap();
    let b = field.bands.expect("sheet 104 has cables and field devices below its terminals");
    assert_eq!(b.origin, Origin::Estimated);
    assert!(b.value.cable > 0.0 && b.value.device > b.value.cable, "{b:?}");
    assert!(s.model(1).unwrap().bands.is_none(), "no terminal line, no bands");
}

#[test]
fn the_page_title_names_a_principle_diagram() {
    let k = kxewf::estimate::sheet_kind_of_title("Prinzipschema Lüftung").expect("title with Prinzip");
    assert_eq!((k.value, k.origin), (SheetKind::Principle, Origin::Estimated));
    assert!(kxewf::estimate::sheet_kind_of_title("Einspeisung").is_none());
    let (s, _p) = open();
    assert_eq!(s.sheet_kind(1).origin, Origin::Estimated, "without a choice every kind from EWF is estimated");
}

#[test]
fn terminals_carry_an_estimated_kind() {
    let (s, _p) = open();
    let devices = s.devices();
    let all = devices.placements();
    let terminals: Vec<_> = all.iter().filter(|p| p.class == Class::Terminal).collect();
    assert!(!terminals.is_empty(), "the sample has terminal strips");
    assert!(terminals.iter().all(|p| p.terminal.is_some_and(|k| k.origin == Origin::Estimated)), "EWF stores no terminal kind");
    assert!(all.iter().filter(|p| p.class != Class::Terminal).all(|p| p.terminal.is_none()));
    let pe = terminals.iter().find(|p| p.pins.first().is_some_and(|n| n == "PE")).expect("a PE terminal in the sample");
    assert_eq!(pe.terminal.map(|k| k.value), Some(TerminalKind::PE));

    let k = |name: &str, number: &str| kxewf::estimate::terminal_kind(name, number).value;
    assert_eq!(k("Trennklemme 4 mm²", "3"), TerminalKind::Disconnect);
    assert_eq!(k("Sicherungsklemme", "PE"), TerminalKind::Fuse, "the name says more than the number");
    assert_eq!(k("Klemme", " n "), TerminalKind::N);
    assert_eq!(k("Klemme", "12"), TerminalKind::Through);
}

#[test]
fn cable_designations_give_cores_cross_section_and_shield() {
    use kxewf::estimate::{cable_attrs, core_size};
    assert_eq!(core_size("NYM-J 5x2,5"), Some((Some(5), Some(2.5))));
    assert_eq!(core_size("H05VV-F 3G1.5"), Some((Some(3), Some(1.5))), "the 05 of the type is no size");
    assert_eq!(core_size("LiYCY 4 x 0,75 mm²"), Some((Some(4), Some(0.75))));
    assert_eq!(core_size("J-Y(ST)Y 2x2x0,8"), Some((Some(4), Some(0.5))), "pairs × cores × wire diameter");
    assert_eq!(core_size("NYCY 4x10/10"), Some((Some(4), Some(10.0))));
    assert_eq!(core_size("2,5 mm²"), Some((None, Some(2.5))));
    assert_eq!(core_size("ÖLFLEX CLASSIC 110 CY"), None);

    let shielded = |a: &str| cable_attrs(a, "").shielded.map(|k| k.value);
    assert_eq!(shielded("J-Y(ST)Y 2x2x0,8"), Some(true));
    assert_eq!(shielded("LiYCY 4x0,75"), Some(true));
    assert_eq!(shielded("ÖLFLEX CLASSIC 110 CY 4G0,75"), Some(true));
    assert_eq!(shielded("NYM-J 5x2,5"), Some(false));
    assert_eq!(shielded(""), None, "nothing stored, nothing known");

    let a = cable_attrs("NYM-J", "5x1,5");
    assert_eq!(a.article.as_ref().map(|k| (k.value.as_str(), k.origin)), Some(("NYM-J", Origin::Stored)));
    assert_eq!(a.cores, Some(Known::estimated(5)), "from the text when the article has no size");
    assert_eq!(a.cross_section_mm2, Some(Known::estimated(1.5)));
    assert_eq!(cable_attrs("", "2,5").cross_section_mm2, Some(Known::estimated(2.5)), "a bare number at the cable is its cross-section");
}

#[test]
fn cables_are_objects_of_their_own_with_type_data_and_cores_a_colour_with_origin() {
    let (mut s, _p) = open();
    let devices = s.devices();
    let symbols: Vec<_> = devices.placements().iter().filter(|p| p.class == Class::Cable && p.role == Role::Main).collect();
    assert!(!symbols.is_empty(), "the sample has cables");
    assert!(symbols.iter().all(|p| p.device.is_none() && p.cable.is_some_and(|c| devices.cable(c).is_some())), "a cable symbol shows a cable, not a device");
    assert!(devices.devices().iter().all(|d| d.class != Class::Cable), "no cable is a device");
    assert_eq!(devices.cables().len(), symbols.iter().filter_map(|p| p.cable).collect::<std::collections::HashSet<_>>().len());
    // the sample stores neither article nor text at its cables: everything stays empty instead of guessed
    assert!(devices.cables().iter().all(|c| c.attrs == CableAttrs::default()), "{:?}", devices.cables().iter().map(|c| &c.attrs).collect::<Vec<_>>());

    let cores = s.cable_cores(&HashMap::new()).unwrap();
    assert!(!cores.is_empty());
    assert!(cores.iter().all(|c| c.core_color.is_none_or(|k| k.origin == Origin::Estimated)), "without a hand entry a colour is estimated");
    let key = cores[0].key();
    let by_hand = s.cable_cores(&HashMap::from([(key.clone(), "orange".to_string())])).unwrap();
    let c = by_hand.iter().find(|c| c.key() == key).unwrap();
    assert_eq!((c.color.as_str(), c.core_color), ("orange", Some(Known::set(CoreColor::Orange))));
}

#[test]
fn plc_channels_carry_address_class_and_signal_with_origin() {
    use kxewf::raw::Record;
    let (mut s, _p) = open();
    assert!(s.devices().placements().iter().all(|p| p.channel.is_none()), "the sample has no PLC channels");
    // a card with a channel row for a potential-free contact and its box on sheet 104, as EWF stores them
    let p = s.project_mut().unwrap();
    let pge = p.page_by_num(104).unwrap().index.to_string();
    let first = p.next_sym_index();
    let (card, row, bx, plain) = (first, first + 1, first + 2, first + 3);
    let sym = |id: i64, lines: &[(&str, &str)]| {
        let mut r = Record::new(format!("Sym {id}"));
        for (k, v) in lines {
            r.set(k, v);
        }
        r
    };
    let (row_s, bx_s, card_s) = (row.to_string(), bx.to_string(), card.to_string());
    p.put_sym(sym(card, &[("kind", "MMod_D"), ("lage", "104.1"), ("pge", &pge), ("typ", "PCD2.E165")]));
    p.put_sym(sym(row, &[("kind", "lMod_000"), ("lage", "104.1"), ("pge", &pge), ("sym", &bx_s), ("mod", &card_s), ("txt", "AS1.Slot11.DI00"), ("name", "SPS DP (Pot.frei) NO")]));
    p.put_sym(sym(bx, &[("kind", "LAbb_inp"), ("lage", "104.2"), ("pge", &pge), ("sym", &row_s), ("txt", "AS1.Slot11.DI00"), ("name", "SPS unten")]));
    p.put_sym(sym(plain, &[("kind", "LAbb_out"), ("lage", "104.3"), ("pge", &pge), ("name", "SPS unten")]));

    let devices = s.devices();
    let at = |id: i64| devices.placement(kxewf::devices::placement_id(id)).unwrap().channel.clone();
    let r = at(row).expect("a channel row is a channel");
    assert_eq!(r.address, Some(Known::stored("AS1.Slot11.DI00".to_string())), "the address is stored");
    assert_eq!(r.class, Some(Known::estimated(IoClass::Di)), "the class is read from the address");
    assert_eq!(r.signal, Some(Known::estimated(Signal::Contact)), "the row for potential-free contacts names the signal");
    let b = at(bx).expect("a box is a channel");
    assert_eq!((b.class, b.signal), (Some(Known::estimated(IoClass::Di)), None), "EWF stores no signal");
    assert_eq!(at(plain), Some(kxmodel::ChannelAttrs::default()), "a box without address knows nothing");
    assert!(at(card).is_none(), "the card itself is no channel");
}

#[test]
fn potentials_come_from_named_interruption_points() {
    let (s, _p) = open();
    let kinds = |page: i64| -> Vec<(String, PotentialKind, Option<f64>)> {
        let m = s.model(page).unwrap();
        let mut v: Vec<_> = m.nets.iter().filter_map(|n| n.potential.as_ref()).map(|p| (p.name.value.clone(), p.kind.value, p.volts.map(|v| v.value))).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    };
    let power = kinds(102);
    let names: Vec<&str> = power.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(names, ["L1", "L2", "L3", "N", "PE"]);
    assert!(power.contains(&("PE".into(), PotentialKind::PE, Some(0.0))) && power.contains(&("L1".into(), PotentialKind::L1, Some(230.0))));
    let control = kinds(103);
    assert!(control.iter().any(|p| p.1 == PotentialKind::DcPlus) && control.iter().any(|p| p.1 == PotentialKind::DcZero), "{control:?}");

    // the name is stored in EWF, what it means is estimated
    let m = s.model(102).unwrap();
    let p = m.nets.iter().find_map(|n| n.potential.as_ref()).unwrap();
    assert_eq!((p.name.origin, p.kind.origin), (Origin::Stored, Origin::Estimated));
}

#[test]
fn ewf_stores_no_wire_attributes() {
    let (s, _p) = open();
    for (n, _) in s.page_list() {
        let m = s.model(n).unwrap();
        assert_eq!(m.wire_origin, Origin::Estimated, "sheet {n}: wires are told apart by line width");
        assert!(m.conductors.iter().all(|c| c.attrs == ConductorAttrs::default()), "sheet {n}: EWF has no cross-section or colour");
    }
}
