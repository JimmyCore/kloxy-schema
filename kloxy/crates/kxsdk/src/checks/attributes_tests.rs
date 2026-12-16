//! The attribute checks on sheets built by hand.

use super::attributes::*;
use kxmodel::connections::Severity;
use kxmodel::{
    ChannelAttrs, Class, Device, DeviceId, Devices, ElementId, FieldKind, IoClass, Known, Net, Pin, Placement, PlacementId, PlacementInfo, Potential, PotentialKind, Role, Sheet, SheetId, Signal,
    TerminalKind,
};

fn e(n: u32) -> ElementId {
    ElementId::from_u32(n)
}

fn pid(n: i64) -> PlacementId {
    PlacementId::from_i64(n)
}

/// A device with pins `(element id, name)`; its placement id is `p`.
fn placed(first: u32, p: i64, class: Class, pins: &[(u32, &str)]) -> Placement {
    Placement {
        id: e(first),
        members: std::iter::once(first).chain(pins.iter().map(|x| x.0)).map(e).collect(),
        symbol: e(first),
        symbol_name: String::new(),
        scale: 100,
        article: String::new(),
        class,
        role: Role::Main,
        family: Default::default(),
        at: [0.0, 0.0],
        bbox: None,
        frame: None,
        placement: Some(pid(p)),
        master: None,
        pins: pins.iter().map(|(id, name)| Pin { id: e(*id), name: name.to_string(), at: [0.0, 0.0] }).collect(),
        texts: vec![],
    }
}

/// A sheet whose nets are given by the pins and wires in them.
fn sheet(id: u32, nets: Vec<Net>, devices: Vec<Placement>) -> Sheet {
    let mut s = Sheet { id: SheetId::from_u32(id), devices, ..Default::default() };
    for (i, n) in nets.iter().enumerate() {
        for x in n.pins.iter().chain(&n.wires).chain(&n.junctions) {
            s.net_index.insert(*x, i);
        }
    }
    s.nets = nets;
    s
}

fn net(pins: &[u32], wires: &[u32], potential: Option<Potential>) -> Net {
    Net { pins: pins.iter().map(|p| e(*p)).collect(), wires: wires.iter().map(|w| e(*w)).collect(), potential, ..Default::default() }
}

/// A potential as the user sets it.
fn set(name: &str, kind: PotentialKind, volts: Option<f64>) -> Potential {
    Potential { name: Known::set(name.into()), kind: Known::set(kind), volts: volts.map(Known::set) }
}

fn info(p: i64, device: Option<i64>, class: Class) -> PlacementInfo {
    PlacementInfo {
        id: pid(p),
        device: device.map(DeviceId::from_i64),
        page: 1,
        location: String::new(),
        class,
        role: Role::Main,
        letter: String::new(),
        symbol: String::new(),
        name: String::new(),
        article: String::new(),
        pins: vec![],
        master: None,
        partner: None,
        slots: vec![],
        texts: vec![],
        card: None,
        terminal: None,
        cable: None,
        channel: None,
    }
}

fn device(id: i64, tag: &str, class: Class) -> Device {
    Device { id: DeviceId::from_i64(id), tag: tag.into(), class, plant: String::new(), place: String::new(), placements: vec![] }
}

fn views(sheets: &[Sheet]) -> Vec<SheetView<'_>> {
    sheets.iter().enumerate().map(|(i, s)| SheetView { id: s.id, page: 100 + i as i64, sheet: s }).collect()
}

/// A terminal of kind `kind` (as stored by the project) with its two sides in `a` and `b`.
fn terminal(p: i64, kind: Option<Known<TerminalKind>>) -> PlacementInfo {
    PlacementInfo { terminal: kind, ..info(p, None, Class::Terminal) }
}

#[test]
fn a_potential_is_carried_through_terminal_and_break_point_to_the_other_sheet() {
    // sheet 1: net 0 carries L1 and runs through terminal 20 into net 1, which ends at break point 30
    let a = sheet(
        1,
        vec![net(&[11], &[1], Some(set("L1", PotentialKind::L1, Some(230.0)))), net(&[12, 31], &[2], None)],
        vec![placed(10, 20, Class::Terminal, &[(11, "1"), (12, "2")]), placed(30, 30, Class::Break, &[(31, "L1")])],
    );
    // sheet 2: the counterpart of the break point starts net 0; net 1 is somewhere else
    let b = sheet(2, vec![net(&[41], &[3], None), net(&[51], &[4], None)], vec![placed(40, 40, Class::Break, &[(41, "L1")]), placed(50, 50, Class::Equipment, &[(51, "1")])]);
    let mut partner = info(30, None, Class::Break);
    partner.partner = Some(pid(40));
    let reg = Devices::new(vec![], vec![], vec![terminal(20, None), partner, info(40, None, Class::Break), info(50, None, Class::Equipment)]);
    let sheets = [a, b];
    let report = check(&views(&sheets), &reg);

    let group = report.potential_of(SheetId::from_u32(2), 0).expect("the net after the break point carries the potential");
    let carried = group.carried().expect("a carried potential");
    assert_eq!((carried.name.as_str(), carried.kind.map(|k| k.value), carried.kind.map(|k| k.origin)), ("L1", Some(PotentialKind::L1), Some(kxmodel::Origin::Set)));
    assert_eq!(group.nets.len(), 3, "net 0 and 1 of sheet 1 and net 0 of sheet 2");
    assert!(report.potential_of(SheetId::from_u32(2), 1).is_none(), "the other net on sheet 2 carries nothing");
    assert!(report.findings.is_empty(), "{:?}", report.findings);
}

#[test]
fn pe_meeting_n_in_a_net_is_found_with_both_elements() {
    // net 0 carries N; a terminal of kind PE hangs on it
    let s = sheet(1, vec![net(&[11], &[1], Some(set("N", PotentialKind::N, Some(0.0))))], vec![placed(10, 20, Class::Terminal, &[(11, "PE")])]);
    let reg = Devices::new(vec![], vec![], vec![terminal(20, Some(Known::set(TerminalKind::PE)))]);
    let sheets = [s];
    let report = check(&views(&sheets), &reg);

    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    let f = &report.findings[0];
    assert_eq!((f.rule, f.severity), (AttrRule::PotentialClash, Severity::Error));
    assert!(f.text.contains("N und PE") || f.text.contains("PE und N"), "{}", f.text);
    let ids: Vec<ElementId> = f.objs.iter().map(|o| o.id).collect();
    assert!(ids.contains(&e(1)) && ids.contains(&e(11)), "the net's wire and the terminal's pin: {ids:?}");
}

#[test]
fn l1_on_n_across_sheets_names_both_sheets() {
    let a = sheet(1, vec![net(&[11], &[1], Some(set("L1", PotentialKind::L1, None)))], vec![placed(10, 30, Class::Break, &[(11, "L1")])]);
    let b = sheet(2, vec![net(&[21], &[2], Some(set("N", PotentialKind::N, None)))], vec![placed(20, 40, Class::Break, &[(21, "N")])]);
    let mut from = info(30, None, Class::Break);
    from.partner = Some(pid(40));
    let reg = Devices::new(vec![], vec![], vec![from, info(40, None, Class::Break)]);
    let sheets = [a, b];
    let report = check(&views(&sheets), &reg);

    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    let f = &report.findings[0];
    assert_eq!(f.rule, AttrRule::PotentialClash);
    assert!(f.text.contains("L1 und N") && f.text.contains("Blätter 100, 101"), "{}", f.text);
    let on: Vec<SheetId> = f.objs.iter().map(|o| o.sheet).collect();
    assert_eq!(on, vec![SheetId::from_u32(1), SheetId::from_u32(2)]);
}

#[test]
fn pen_goes_with_pe_or_n_but_not_with_both() {
    let on_pen = |terminals: Vec<(&str, TerminalKind)>| {
        let devices: Vec<Placement> = terminals.iter().enumerate().map(|(i, (name, _))| placed(10 + 10 * i as u32, 20 + i as i64, Class::Terminal, &[(11 + 10 * i as u32, name)])).collect();
        let pins: Vec<u32> = (0..terminals.len() as u32).map(|i| 11 + 10 * i).collect();
        let s = sheet(1, vec![net(&pins, &[1], Some(set("PEN", PotentialKind::PEN, None)))], devices);
        let reg = Devices::new(vec![], vec![], terminals.iter().enumerate().map(|(i, (_, k))| terminal(20 + i as i64, Some(Known::set(*k)))).collect());
        let sheets = [s];
        check(&views(&sheets), &reg).findings
    };
    assert!(on_pen(vec![("PE", TerminalKind::PE)]).is_empty());
    assert!(on_pen(vec![("N", TerminalKind::N)]).is_empty());
    assert_eq!(on_pen(vec![("PE", TerminalKind::PE), ("N", TerminalKind::N)]).len(), 1, "PE and N together are PE on N, even on a PEN net");
}

#[test]
fn two_named_potentials_of_the_other_kind_clash_only_when_the_names_differ() {
    // two sheets joined by a break point, each with a named potential
    let joined = |second: &str| {
        let a = sheet(1, vec![net(&[31], &[1], Some(set("Spannung 2", PotentialKind::Other, None)))], vec![placed(30, 41, Class::Break, &[(31, "S")])]);
        let b = sheet(2, vec![net(&[51], &[2], Some(set(second, PotentialKind::Other, None)))], vec![placed(50, 42, Class::Break, &[(51, "S")])]);
        let mut link = info(42, None, Class::Break);
        link.partner = Some(pid(41));
        let reg = Devices::new(vec![], vec![], vec![info(41, None, Class::Break), link]);
        let sheets = [a, b];
        check(&views(&sheets), &reg).findings
    };
    assert_eq!(joined("Steuerspannung").len(), 1);
    assert!(joined(" spannung 2 ").is_empty(), "the same name up to blanks and case");
}
#[test]
fn different_voltages_in_one_net_are_a_mix_but_a_reference_is_not() {
    let volts = |v: f64| Potential { name: Known::set(format!("{v} V")), kind: Known::estimated(PotentialKind::Other), volts: Some(Known::set(v)) };
    // 24 V and 230 V joined through a terminal
    let s = sheet(1, vec![net(&[11], &[1], Some(volts(24.0))), net(&[12], &[2], Some(volts(230.0)))], vec![placed(10, 20, Class::Terminal, &[(11, "1"), (12, "2")])]);
    let reg = Devices::new(vec![], vec![], vec![terminal(20, None)]);
    let sheets = [s];
    let report = check(&views(&sheets), &reg);
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert_eq!(report.findings[0].rule, AttrRule::VoltageMix);
    assert!(report.findings[0].text.contains("24 V und 230 V"), "{}", report.findings[0].text);

    // 0 V and 24 V are no mix
    let s = sheet(1, vec![net(&[11], &[1], Some(volts(0.0))), net(&[12], &[2], Some(volts(24.0)))], vec![placed(10, 20, Class::Terminal, &[(11, "1"), (12, "2")])]);
    let sheets = [s];
    assert!(check(&views(&sheets), &reg).findings.is_empty());
}

#[test]
fn estimated_values_never_make_a_finding() {
    // L1 and N as the import estimates them from break point names, joined through a terminal
    let s = sheet(
        1,
        vec![net(&[11], &[1], Potential::from_stored_name("L1")), net(&[12], &[2], Potential::from_stored_name("N")), net(&[13], &[3], Potential::from_stored_name("+24V"))],
        vec![placed(10, 20, Class::Terminal, &[(11, "1"), (12, "2"), (13, "3")])],
    );
    let reg = Devices::new(vec![], vec![], vec![terminal(20, Some(Known::estimated(TerminalKind::PE)))]);
    let sheets = [s];
    let report = check(&views(&sheets), &reg);
    assert!(report.findings.is_empty(), "{:?}", report.findings);
    let group = report.potential_of(SheetId::from_u32(1), 0).expect("the estimates are still shown");
    assert_eq!(group.sources.len(), 6, "three nets, and the PE terminal at each of them");
    assert!(group.sources.iter().all(|s| s.kind.is_some_and(|k| k.is_estimated())));
}

/// A sensor wired to a PLC channel through one net.
fn sensor_on_channel(signal: Option<Known<Signal>>, class: Option<Known<IoClass>>, channel_signal: Option<Known<Signal>>) -> Vec<AttrFinding> {
    let s = sheet(1, vec![net(&[11, 21], &[1], None)], vec![placed(10, 20, Class::Field(FieldKind::Sensor), &[(11, "1")]), placed(20, 21, Class::PlcChannel, &[(21, "DI0")])]);
    let mut sensor = info(20, Some(1), Class::Field(FieldKind::Sensor));
    sensor.channel = Some(ChannelAttrs { signal, ..Default::default() });
    let mut chan = info(21, Some(2), Class::PlcChannel);
    chan.channel = Some(ChannelAttrs { address: Some(Known::stored("AS1.Slot11.DI00".into())), class, signal: channel_signal });
    let reg = Devices::new(vec![device(1, "104R2", Class::Field(FieldKind::Sensor)), device(2, "103A2", Class::PlcModule)], vec![], vec![sensor, chan]);
    let sheets = [s];
    check(&views(&sheets), &reg).findings
}

#[test]
fn a_4_20_ma_sensor_on_a_digital_input_is_found() {
    let found = sensor_on_channel(Some(Known::set(Signal::Ma4to20)), Some(Known::set(IoClass::Di)), None);
    assert_eq!(found.len(), 1, "{found:?}");
    let f = &found[0];
    assert_eq!((f.rule, f.severity), (AttrRule::SignalMismatch, Severity::Error));
    assert!(f.text.contains("4–20 mA") && f.text.contains("-104R2") && f.text.contains("Digitaleingang") && f.text.contains("AS1.Slot11.DI00"), "{}", f.text);
    assert_eq!(f.objs.iter().map(|o| o.id).collect::<Vec<_>>(), vec![e(11), e(21)], "the sensor's pin and the channel's pin");
}

#[test]
fn signals_that_fit_or_are_only_estimated_give_no_finding() {
    // 4-20 mA on an analogue input, and on a 0-20 mA channel
    assert!(sensor_on_channel(Some(Known::set(Signal::Ma4to20)), Some(Known::set(IoClass::Ai)), None).is_empty());
    assert!(sensor_on_channel(Some(Known::set(Signal::Ma4to20)), None, Some(Known::set(Signal::Ma0to20))).is_empty());
    // a contact on a 24 V input that supplies it
    assert!(sensor_on_channel(Some(Known::set(Signal::Contact)), Some(Known::set(IoClass::Di)), Some(Known::set(Signal::Di24))).is_empty());
    // the same mismatch, but the channel class is only estimated, or the sensor's signal is
    assert!(sensor_on_channel(Some(Known::set(Signal::Ma4to20)), Some(Known::estimated(IoClass::Di)), None).is_empty());
    assert!(sensor_on_channel(Some(Known::estimated(Signal::Ma4to20)), Some(Known::set(IoClass::Di)), None).is_empty());
    // a channel signal of another kind is found even without a class
    assert_eq!(sensor_on_channel(Some(Known::set(Signal::Ma4to20)), None, Some(Known::set(Signal::V0to10))).len(), 1);
}
