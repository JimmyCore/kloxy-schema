//! Medium lines between the ports of principle symbols.

use super::{ewf_library, principle_sheet};
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxsdk::api::principle::media::{medium_of, style, MEDIA};

/// Two principle symbols on a sheet: their ports attract the wire tool, a medium line between two of them reads back
/// as the medium.
#[test]
fn a_pipe_between_two_ports_snaps_and_reads_back() {
    let (_scratch, dir) = crate::domain::sample("media-pipe");
    let hlk = ewf_library("HLK-Technik");
    let mut s = Session::open(&dir).unwrap();
    principle_sheet(&mut s, 102, 50, "Prinzip");
    let load = |id: &str| SymbolFile::load(&hlk.find(id).unwrap()).unwrap();
    s.place_symbol(50, &load("KTM003"), [300.0, 600.0], None).unwrap();
    s.place_symbol(50, &load("KTY001"), [500.0, 600.0], None).unwrap();
    let ports = s.port_points(50);
    assert!(ports.len() >= 3, "pump and valve have ports: {ports:?}");
    let snap = s.snap_points(50);
    for (p, _) in &ports {
        assert!(snap.iter().any(|q| (q[0] - p[0]).abs() < 0.01 && (q[1] - p[1]).abs() < 0.01), "port {p:?} is a snap point");
    }
    // the right-most port of the pump to the left-most port of the valve
    let pump_out = ports.iter().filter(|(p, _)| p[0] < 400.0).map(|(p, _)| *p).max_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
    let valve_in = ports.iter().filter(|(p, _)| p[0] > 400.0).map(|(p, _)| *p).min_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
    let hv = MEDIA.iter().find(|m| m.short == "HV").unwrap();
    let i = s.add_line(50, pump_out, valve_in, &kxewf::session::store::style_of_stroke(&style(hv))).unwrap();
    let o = s.doc(50).unwrap().obj(i).unwrap();
    assert_eq!(medium_of(&kxewf::session::store::stroke_of_style(&o.style)).map(|m| m.short.as_ref()), Some("HV"));
    assert_eq!(o.raw_nums("line").unwrap(), vec![pump_out[0], pump_out[1], valve_in[0], valve_in[1]]);
}
