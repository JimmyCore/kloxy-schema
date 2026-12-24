//! PLC: station, modules, channels, I/O.

pub(crate) fn delivery_station() -> (kxcore::Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere) {
    let (w, sample, firm, _, _, _) = commands::built("delivery-air");
    (w, sample, firm)
}

mod channel_twice;
mod channels;
mod commands;
mod ea;
mod io_rows;
mod project_points;
mod station;
mod write_back;

/// Wire the first pair for assignment and a separate pair for testing independent controller patterns.
pub(crate) fn wired_coils(w: &mut kxcore::Workspace) {
    use kxmodel::edit::{Edit, Splice, Symbol};
    assert!(kxcore::exec_arg(w, "proj.tagrule", Some("nummer")).ok);
    let symbol = w.doc.book.search("sch\u{fc}tz -11", false, 3).first().unwrap().id.clone();
    let mut pins = Vec::new();
    for (tag, x, y) in [("-K2", 1400.0, 250.0), ("-K3", 1400.0, 500.0), ("-K4", 1580.0, 250.0), ("-K5", 1580.0, 500.0)] {
        let new = crate::projekt::apply_edit(w, 102, |sheet| Edit::Place { sheet, symbol: Symbol::Named(symbol.clone()), at: [x, y], tag: Some(tag.into()), turn: vec![], splice: Splice::default() });
        let m = w.doc.model(102).unwrap();
        let coil = m.devices.iter().find(|d| new.contains(&d.symbol)).unwrap();
        pins.push([coil.pin("A1").unwrap().at, coil.pin("A2").unwrap().at]);
    }
    let wire = |w: &mut kxcore::Workspace, from, to| {
        crate::projekt::apply_edit(w, 102, |sheet| Edit::AddWire { sheet, from, to, stroke: None });
    };
    wire(w, pins[0][0], pins[1][1]);
    wire(w, pins[2][0], pins[3][1]);
    let a = pins[0][1];
    let b = pins[1][0];
    wire(w, a, [a[0] + 100.0, a[1]]);
    wire(w, [a[0] + 100.0, a[1]], [b[0] + 100.0, b[1]]);
    wire(w, [b[0] + 100.0, b[1]], b);
}

/// Use the desktop commands to install the input module before the planner assigns feedback.
pub(crate) fn feedback_station(linked: bool) -> (kxcore::Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere) {
    input_stations(linked, false)
}
pub(crate) fn transfer_station(linked: bool) -> (kxcore::Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere) {
    input_stations(linked, true)
}
fn input_stations(linked: bool, pair: bool) -> (kxcore::Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere) {
    let (mut w, p, firm, page, form) = station::open_sample("pump-feedback");
    if !linked {
        drop(w);
        let native = p.dir().join("standalone.kxs");
        kxadapter::ewf::convert_project(p.path(), &native).unwrap();
        w = kxcore::Workspace::open(&native);
        kxcore::plc::ensure_symbols_now(&mut w);
    }
    station::put_cpu(&mut w, page);
    let placed = kxcore::exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}")));
    assert!(placed.ok, "{}", placed.message);
    if pair {
        let id = kxsdk::api::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
        station::put_on(&mut w, page, &id, 1300., 600.);
        let second = kxcore::exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=2;steckplatz=0;typ=PCD2.E110;blatt=991;formular={form}")));
        assert!(second.ok, "{}", second.message);
    }
    (w, p, firm)
}
