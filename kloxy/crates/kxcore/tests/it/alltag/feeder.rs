//! A field feeder: terminals, cable, field device and wires in one click; the cores run from the terminals to the device,
//! the stubs above the terminals wait for the cabinet. Saved, the EWF project has the strip, the cable and the device.

use super::hilfe::*;
use kxcore::settings::SettingsHere;
use kxcore::{exec, exec_arg};
use kxmodel::{Class, FieldKind};

#[test]
fn a_field_feeder_connects_terminals_cable_core_and_device_and_is_in_the_ewf_project_after_save() {
    let _settings = SettingsHere::enter();
    let (mut w, p) = open("feeder");
    let (num, paper) = new_sheet(&mut w, "Feldgeraete", "elektro");
    let name = w.doc.field_devices().into_iter().find(|d| d.name.contains("PT100")).expect("a PT100 sensor in the libraries").name;
    let r = exec_arg(&mut w, "tool.feeder", Some(&name));
    assert!(r.ok, "{}", r.message);
    let out = click(&mut w, num, paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.5);
    assert!(out.committed.is_some(), "{}", out.message);
    w.input(mouse("cancel", num, 0.0, 0.0));
    assert!(exec(&mut w, "tool.select").ok);

    let m = w.doc.model(num).unwrap();
    let terminals = of_class(&m, Class::Terminal);
    let sensor = of_class(&m, Class::Field(FieldKind::Sensor));
    assert_eq!((terminals.len(), sensor.len()), (3, 1), "three terminals and the sensor: {:?}", m.devices.iter().map(|d| (d.class, d.tag())).collect::<Vec<_>>());
    assert_eq!(of_class(&m, Class::Cable).len(), 3, "one core per terminal, the first carries the cable");
    // every core runs from its terminal to the sensor pin: one net of terminal pin, core pin and sensor pin
    let sensor = sensor[0];
    assert_eq!(sensor.pins.len(), 3);
    for (t, pin) in terminals.iter().zip(&sensor.pins) {
        let tp = t.pins.first().expect("terminal pin");
        assert!(same_net(&m, tp.id, pin.id), "terminal {} reaches the sensor pin {}", tp.name, pin.name);
    }
    // the terminals are numbered 1 to 3 of one strip
    let mut numbers: Vec<String> = terminals.iter().flat_map(|t| t.pins.iter().map(|p| p.name.trim().to_string())).collect();
    numbers.sort();
    assert_eq!(numbers, ["1", "2", "3"]);
    let strip = terminals.iter().map(|t| t.tag()).find(|t| !t.is_empty()).expect("the first terminal shows the tag of the strip");
    let reg = w.doc.devices();
    let strips: std::collections::BTreeSet<_> = terminals.iter().filter_map(|t| reg.placement(t.placement?)?.device).collect();
    assert_eq!(strips.len(), 1, "the three terminals are one strip {strip}");
    // the stubs above the terminals are left open on purpose; nothing else is wrong on the sheet
    let findings: Vec<_> = w.doc.connection_findings().expect("check").into_iter().filter(|f| f.page == num).collect();
    assert!(findings.iter().all(|f| f.text.contains("Offenes Leitungsende")), "{:?}", findings.iter().map(|f| &f.text).collect::<Vec<_>>());
    assert_eq!(findings.len(), 3, "one open stub per terminal");

    // one undo step takes everything back
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(w.doc.model(num).unwrap().devices.is_empty());
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.doc.model(num).unwrap().devices.len(), m.devices.len());

    save(&mut w);
    let s = ewf(p.path());
    let e = s.model(num).unwrap();
    assert_same_drawing(&w.doc.model(num).unwrap(), &e);
    assert_eq!(tags(&e), tags(&w.doc.model(num).unwrap()));
    let reg = s.devices();
    let tag = |t: &str| t.trim_start_matches('-').to_string();
    assert!(reg.devices().iter().any(|d| tag(&d.tag) == tag(&strip)), "the strip {strip} in the EWF register");
    assert_eq!(reg.cables().len(), w.doc.devices().cables().len(), "the cable of the feeder is in the EWF register");
    // the nets are the same when EWF reads the sheet
    let sensor_e = e.devices.iter().find(|d| d.class == Class::Field(FieldKind::Sensor)).expect("the sensor in EWF");
    let term_e = e.devices.iter().find(|d| d.class == Class::Terminal && d.pin("1").is_some()).expect("terminal 1 in EWF");
    assert!(same_net(&e, term_e.pin("1").unwrap().id, sensor_e.pins[0].id), "terminal 1 reaches the sensor in the EWF sheet");
}
