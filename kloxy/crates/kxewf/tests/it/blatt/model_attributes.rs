//! Attributes of the sheet model read from EWF: what EWF stores, what follows by rule, what is estimated, and what
//! stays empty because EWF cannot store it.

use kxewf::session::Session;
use kxmodel::{Class, ConductorAttrs, Origin, PotentialKind, SheetKind, TerminalKind};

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
