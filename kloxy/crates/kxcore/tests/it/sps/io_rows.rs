//! The I/O list of the document: rows of the data points of a controller and their export as CSV.

use crate::zeichnen::hilfe::*;

#[test]
fn io_list_rows_are_consistent_and_export_writes_csv() {
    let (mut w, p) = open("io-rows");
    // the sample has no controller with channel pins: a contactor coil counts as the controller (its pins A1/A2 are DO
    // channels); a second coil on its lower pin is the data point
    start_place(&mut w, "schütz");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let coil = w.sel_ids();
    let model = |w: &Workspace| w.doc.session.as_ref().unwrap().model(PAGE).unwrap();
    let (tag, span) = {
        let m = model(&w);
        let d = m.device_of(coil[0]).expect("coil");
        let (lo, hi) = d.pins.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.at[1]), hi.max(p.at[1])));
        (d.tag(), hi - lo)
    };
    let at2 = [FAR[0], FAR[1] - span];
    w.input(ev("move", at2[0], at2[1]));
    assert!(w.input(ev("down", at2[0], at2[1])).committed.is_some());
    assert!(exec(&mut w, "tool.select").ok);
    let kp = kxsdk::project::sidecar::KProject { controllers: vec![tag], ..Default::default() };
    w.doc.kp = Some(kp);
    let rows = w.doc.io_rows();
    assert!(!rows.is_empty(), "data points at the controller");
    let pages: Vec<i64> = w.info().pages.iter().map(|p| p.num).collect();
    for r in &rows {
        assert!(["DI", "DO", "AI", "AO"].contains(&r.channel));
        assert!(pages.contains(&r.page) || r.page == 0, "sheet {}", r.page);
    }
    let f = p.dir().join("io.csv");
    let n = w.doc.io_export(&f).expect("export");
    assert_eq!(n, rows.len());
    let s = std::fs::read_to_string(&f).unwrap();
    assert!(s.starts_with('\u{feff}') && s.contains("Datenpunkt") && s.contains("\r\n"));
}
