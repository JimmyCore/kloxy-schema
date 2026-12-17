//! The wiring rules on the sample project: each rule finds a seeded fault with its domain message; estimates give a
//! warning, firm values an error.

use super::attributes::{named, set_potential, Sample};
use kxcatalog::{Conn, ConnRole, Current, DeviceType, Limits, Meta, Origin, Status};
use kxmodel::connections::Severity;
use kxmodel::{DeviceId, FieldKind, Known, PotentialKind, Signal};
use kxsdk::api::checks::attributes::check as attributes;
use kxsdk::api::rules::wiring::{check, DeviceFacts, FactsOf, WiringFinding, WiringRule};

fn conn(name: &str, role: ConnRole, limits: Limits) -> Conn {
    Conn { name: name.into(), role, limits, origin: Origin::DataSheet, ..Default::default() }
}

fn released(typ: &str, connections: Vec<Conn>) -> DeviceType {
    DeviceType { meta: Meta { status: Status::Released, ..Meta::new(&format!("geraet.{}", typ.to_lowercase())) }, typ: typ.into(), connections, ..Default::default() }
}

fn typed(ty: DeviceType) -> DeviceFacts {
    DeviceFacts { ty: Some(ty), ..Default::default() }
}

impl Sample {
    fn device(&self, page: i64, tag: &str) -> DeviceId {
        let p = self.placement_by_tag(page, tag);
        self.reg.device_of(p).map(|d| d.id).unwrap_or_else(|| panic!("device {tag}"))
    }

    fn wiring(&self, facts: &FactsOf) -> Vec<WiringFinding> {
        let views = self.views();
        check(&views, &self.reg, &attributes(&views, &self.reg), facts)
    }

    /// The net of the pin named `pin` of device `tag` on sheet `page`.
    fn net_at(&self, page: i64, tag: &str, pin: &str) -> usize {
        let m = self.model(page);
        let d = m.devices.iter().find(|d| d.tag() == tag).unwrap_or_else(|| panic!("{tag}"));
        d.pins.iter().find(|p| p.name == pin).and_then(|p| m.net_of(p.id)).unwrap_or_else(|| panic!("{tag} {pin} in a net"))
    }
}

/// A 24 V DC motor: its windings U1, V1, W1 and PE.
fn small_motor() -> DeviceType {
    let dc24 = || Limits { volts: Some(24.0), current: Some(Current::Dc), ..Default::default() };
    released("M24", vec![conn("U1", ConnRole::Other, dc24()), conn("V1", ConnRole::Other, dc24()), conn("W1", ConnRole::Other, dc24()), conn("PE", ConnRole::Pe, Limits::default())])
}

#[test]
fn a_24_v_connection_on_230_v_is_an_error_and_on_an_estimate_a_warning() {
    let mut s = Sample::open("wiring-volts");
    let motor = s.device(102, "-102M2");
    let facts: FactsOf = [(motor, typed(small_motor()))].into();
    // the winding's net is set to L1, 230 V
    let net = s.net_at(102, "-102M2", "U1");
    set_potential(s.sheet(102), net, named("L1", PotentialKind::L1, Some(230.0)));
    let found = s.wiring(&facts);
    let volts: Vec<&WiringFinding> = found.iter().filter(|f| f.rule == WiringRule::Voltage).collect();
    assert_eq!(volts.len(), 1, "{found:?}");
    assert_eq!(volts[0].text, "Anschluss U1 von -102M2: für 24 V, das Netz führt 230 V (L1).");
    assert_eq!(volts[0].severity, Severity::Error);
    assert_eq!(volts[0].objs.first().map(|o| o.page), Some(102));

    // the same L1 only estimated: a warning
    let estimated = kxmodel::Potential { name: Known::estimated("L1".into()), kind: Known::estimated(PotentialKind::L1), volts: Some(Known::estimated(230.0)) };
    set_potential(s.sheet(102), net, estimated);
    let found = s.wiring(&facts);
    assert_eq!(found.iter().filter(|f| f.rule == WiringRule::Voltage).map(|f| f.severity).collect::<Vec<_>>(), [Severity::Warning]);
}

#[test]
fn a_dc_connection_on_an_ac_net_is_found() {
    let mut s = Sample::open("wiring-acdc");
    let motor = s.device(102, "-102M2");
    let mut ty = small_motor();
    ty.connections[0].limits.volts = None;
    let facts: FactsOf = [(motor, typed(ty))].into();
    let net = s.net_at(102, "-102M2", "U1");
    set_potential(s.sheet(102), net, named("L1", PotentialKind::L1, None));
    let found = s.wiring(&facts);
    assert_eq!(
        found.iter().filter(|f| f.rule == WiringRule::Voltage).map(|f| f.text.as_str()).collect::<Vec<_>>(),
        ["Anschluss U1 von -102M2: für Gleichspannung, das Netz führt Wechselspannung (L1)."]
    );
}

#[test]
fn l_on_pe_is_found() {
    let mut s = Sample::open("wiring-role");
    let motor = s.device(102, "-102M2");
    let facts: FactsOf = [(motor, typed(small_motor()))].into();
    // the motors' PE net is set to L1
    let pe = s.net_at(102, "-102M2", "PE");
    set_potential(s.sheet(102), pe, named("L1", PotentialKind::L1, Some(230.0)));
    let found = s.wiring(&facts);
    let role: Vec<&str> = found.iter().filter(|f| f.rule == WiringRule::Role).map(|f| f.text.as_str()).collect();
    assert_eq!(role, ["Anschluss PE von -102M2: PE liegt auf L1."], "{found:?}");
    assert!(found.iter().filter(|f| f.rule == WiringRule::Role).all(|f| f.severity == Severity::Error));
}

#[test]
fn without_seeds_the_sample_has_no_wiring_findings() {
    let s = Sample::open("wiring-clean");
    let motor = s.device(102, "-102M2");
    let mut ty = small_motor();
    ty.connections.iter_mut().for_each(|c| c.limits = Limits::default());
    let facts: FactsOf = [(motor, typed(ty))].into();
    assert!(s.wiring(&facts).is_empty());
}

#[test]
fn more_contacts_drawn_than_the_device_has_is_found() {
    let s = Sample::open("wiring-contacts");
    let motor = s.device(102, "-102M2");
    let mut ty = small_motor();
    ty.connections.retain(|c| c.name != "PE");
    let mut facts: FactsOf = [(motor, typed(ty.clone()))].into();
    let found = s.wiring(&facts);
    let contacts: Vec<&WiringFinding> = found.iter().filter(|f| f.rule == WiringRule::Contacts).collect();
    assert_eq!(contacts.len(), 1, "{found:?}");
    assert_eq!(contacts[0].text, "-102M2: Anschluss PE ist gezeichnet, den hat der Typ M24 nicht (mehr gezeichnet, als das Gerät hat).");
    assert_eq!(contacts[0].severity, Severity::Error);
    // a draft type only warns
    ty.meta.status = Status::Draft;
    facts.insert(motor, typed(ty));
    assert_eq!(s.wiring(&facts).iter().filter(|f| f.rule == WiringRule::Contacts).map(|f| f.severity).collect::<Vec<_>>(), [Severity::Warning]);
}

#[test]
fn a_signal_the_input_cannot_read_is_found() {
    let mut s = Sample::open("wiring-signal");
    // the sensor's first wire goes on to input 0 of the PLC card
    let (sensor_net, input_net) = (s.net_of_pin(104, s.placement_by_tag(104, "-104R2"), true), s.net_at(103, "-103A2", "0"));
    s.link((104, sensor_net), (103, input_net), 990_000);
    let sensor = s.placement_by_tag(104, "-104R2");
    s.edit(sensor, |i| {
        i.class = kxmodel::Class::Field(FieldKind::Sensor);
        i.channel = Some(kxmodel::ChannelAttrs { signal: Some(Known::set(Signal::Pt1000)), ..Default::default() });
    });
    let card = s.device(103, "-103A2");
    let reads = |signals: &[&str]| Limits { signals: signals.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    let mut facts: FactsOf = [(card, typed(released("PCD2.M4560", vec![conn("0", ConnRole::SignalIn, reads(&["0-10V"]))])))].into();
    let found = s.wiring(&facts);
    let signal: Vec<&WiringFinding> = found.iter().filter(|f| f.rule == WiringRule::Signal).collect();
    assert_eq!(signal.len(), 1, "{found:?}");
    assert_eq!(signal[0].text, format!("Signal {} von -104R2 passt nicht an Anschluss 0 von -103A2 (liest {}).", Signal::Pt1000.label(), Signal::V0to10.label()));
    assert_eq!(signal[0].objs.len(), 2);
    // an input that reads Pt1000 is fine
    facts.insert(card, typed(released("PCD2.M4560", vec![conn("0", ConnRole::SignalIn, reads(&["0-10V", "Pt1000"]))])));
    assert!(s.wiring(&facts).iter().all(|f| f.rule != WiringRule::Signal));
}

#[test]
fn a_supply_and_a_fuse_feeding_more_than_rated_are_found() {
    let s = Sample::open("wiring-overload");
    // the 24 V supply -101T2 is rated 0.1 A; the PLC card on its L+ draws 10 VA
    let supply = s.device(101, "-101T2");
    let card = s.device(103, "-103A2");
    let out = Limits { amps: Some(0.1), volts: Some(24.0), current: Some(Current::Dc), ..Default::default() };
    let mut facts: FactsOf = [
        (
            supply,
            typed(released(
                "NG24",
                vec![
                    conn("L", ConnRole::L, Limits::default()),
                    conn("N", ConnRole::N, Limits::default()),
                    conn("PE", ConnRole::Pe, Limits::default()),
                    conn("+", ConnRole::Plus, out),
                    conn("-", ConnRole::Zero, Limits::default()),
                ],
            )),
        ),
        (card, DeviceFacts { va: Some(10.0), ..Default::default() }),
    ]
    .into();
    let found = s.wiring(&facts);
    let over: Vec<&str> = found.iter().filter(|f| f.rule == WiringRule::Overload).map(|f| f.text.as_str()).collect();
    assert_eq!(over, ["Netzgerät -101T2 (NG24) ist für 0,1 A, angeschlossen sind 0,42 A: -103A2 0,42 A."], "{found:?}");

    // the fuse -101F2 feeds the supply: 200 VA at 230 V on a 0.5 A fuse
    let fuse = s.device(101, "-101F2");
    let rated = Limits { amps: Some(0.5), volts: Some(230.0), ..Default::default() };
    facts.insert(
        fuse,
        typed(released("LS 0,5A", vec![conn("1", ConnRole::L, Limits::default()), conn("2", ConnRole::L, rated.clone()), conn("3", ConnRole::N, Limits::default()), conn("4", ConnRole::N, rated)])),
    );
    facts.get_mut(&supply).unwrap().va = Some(200.0);
    let found = s.wiring(&facts);
    let over: Vec<&str> = found.iter().filter(|f| f.rule == WiringRule::Overload).map(|f| f.text.as_str()).collect();
    assert!(over.contains(&"Sicherung -101F2 (LS 0,5A) ist für 0,5 A, angeschlossen sind 0,87 A: -101T2 0,87 A."), "{over:?}");
}
