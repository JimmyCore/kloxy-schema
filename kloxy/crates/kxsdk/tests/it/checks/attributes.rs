//! The attribute checks on the sample project: each rule finds a seeded fault, and the estimates the EWF import makes
//! never make a finding.

use kxewf::session::Session;
use kxmodel::{ChannelAttrs, Class, Devices, ElementId, IoClass, Known, Placement, PlacementId, PlacementInfo, Potential, PotentialKind, Role, Sheet, SheetId, Signal, TerminalKind};
use kxsdk::checks::attributes::*;

/// The models and the device register of a working copy, which a test may change before it checks.
pub(super) struct Sample {
    _p: kxtest::Projekt,
    session: Session,
    sheets: Vec<(SheetId, i64, Sheet)>,
    pub(super) reg: Devices,
}

impl Sample {
    pub(super) fn open(tag: &str) -> Sample {
        let p = kxtest::Projekt::mehrzweckhalle(&format!("kxsdk-attr-{tag}"));
        let mut session = Session::open(p.path()).expect("open the sample project");
        let mut sheets = Vec::new();
        for page in session.page_nums() {
            session.ensure_loaded(page).unwrap();
            sheets.push((session.sheet_id(page).expect("sheet id"), page, (*session.model(page).expect("model")).clone()));
        }
        let reg = (*session.devices()).clone();
        Sample { _p: p, session, sheets, reg }
    }

    pub(super) fn sheet(&mut self, page: i64) -> &mut Sheet {
        &mut self.sheets.iter_mut().find(|s| s.1 == page).expect("sheet").2
    }

    pub(super) fn model(&self, page: i64) -> &Sheet {
        &self.sheets.iter().find(|s| s.1 == page).expect("sheet").2
    }

    pub(super) fn id(&self, page: i64) -> SheetId {
        self.sheets.iter().find(|s| s.1 == page).expect("sheet").0
    }

    pub(super) fn views(&self) -> Vec<SheetView<'_>> {
        self.sheets.iter().map(|(id, page, sheet)| SheetView { id: *id, page: *page, sheet }).collect()
    }

    pub(super) fn run(&self) -> AttrReport {
        check(&self.views(), &self.reg)
    }

    /// The net of a sheet that the import named `name` (a break point on it says so).
    pub(super) fn net_named(&self, page: i64, name: &str) -> usize {
        self.model(page).nets.iter().position(|n| n.potential.as_ref().is_some_and(|p| p.name.value == name)).unwrap_or_else(|| panic!("a net {name} on sheet {page}"))
    }

    /// The placement of the device with this tag.
    pub(super) fn placement_by_tag(&self, page: i64, tag: &str) -> PlacementId {
        self.model(page).devices.iter().find(|d| d.tag() == tag).and_then(|d| d.placement).unwrap_or_else(|| panic!("device {tag} on sheet {page}"))
    }

    /// The placement of the terminal with this pin name.
    pub(super) fn terminal_with_pin(&self, page: i64, pin: &str) -> PlacementId {
        let found = self.model(page).devices.iter().find(|d| d.class == Class::Terminal && d.pins.iter().any(|p| p.name == pin));
        found.and_then(|d| d.placement).unwrap_or_else(|| panic!("terminal {pin} on sheet {page}"))
    }

    /// The net of a pin of the device `p` (the first or the last one).
    pub(super) fn net_of_pin(&self, page: i64, p: PlacementId, first: bool) -> usize {
        let m = self.model(page);
        let d = m.devices.iter().find(|d| d.placement == Some(p)).expect("device on the sheet");
        let pin = if first { d.pins.first() } else { d.pins.last() };
        pin.and_then(|pin| m.net_of(pin.id)).expect("a pin in a net")
    }

    /// Changes the register entry of a placement.
    pub(super) fn edit(&mut self, p: PlacementId, f: impl FnOnce(&mut PlacementInfo)) {
        let mut placements = self.reg.placements().to_vec();
        f(placements.iter_mut().find(|i| i.id == p).expect("placement in the register"));
        self.reg = Devices::new(self.reg.devices().to_vec(), placements);
    }

    /// Wires net `a` of one sheet to net `b` of another the way a break point pair does.
    pub(super) fn link(&mut self, (page_a, net_a): (i64, usize), (page_b, net_b): (i64, usize), tag: i64) {
        let (pa, pb) = (PlacementId::from_i64(tag), PlacementId::from_i64(tag + 1));
        for (page, net, own, partner) in [(page_a, net_a, pa, Some(pb)), (page_b, net_b, pb, None)] {
            let pin = ElementId::from_u32(900_000 + own.as_i64() as u32);
            let s = self.sheet(page);
            s.devices.push(break_point(own, pin));
            s.net_index.insert(pin, net);
            s.nets[net].pins.push(pin);
            let mut placements = self.reg.placements().to_vec();
            placements.push(PlacementInfo { partner, ..register_entry(own, Class::Break) });
            self.reg = Devices::new(self.reg.devices().to_vec(), placements);
        }
    }
}

fn break_point(p: PlacementId, pin: ElementId) -> Placement {
    Placement {
        id: pin,
        members: vec![pin],
        symbol: pin,
        symbol_name: String::new(),
        article: String::new(),
        class: Class::Break,
        role: Role::Main,
        family: Default::default(),
        at: [0.0, 0.0],
        bbox: None,
        frame: None,
        placement: Some(p),
        master: None,
        pins: vec![kxmodel::Pin { id: pin, name: "X".into(), at: [0.0, 0.0] }],
        texts: vec![],
    }
}

fn register_entry(p: PlacementId, class: Class) -> PlacementInfo {
    PlacementInfo {
        id: p,
        device: None,
        page: 0,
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

pub(super) fn set_potential(s: &mut Sheet, net: usize, p: Potential) {
    s.nets[net].potential = Some(p);
}

pub(super) fn named(name: &str, kind: PotentialKind, volts: Option<f64>) -> Potential {
    Potential { name: Known::set(name.into()), kind: Known::set(kind), volts: volts.map(Known::set) }
}

#[test]
fn without_seeds_the_estimates_are_carried_across_sheets_and_nothing_is_found() {
    let s = Sample::open("clean");
    let report = s.run();
    assert!(report.findings.is_empty(), "{:?}", report.findings);

    // the L1 net of sheet 102 continues into sheet 101 through the break points
    let (supply, power) = (s.id(101), s.id(102));
    let group = report.potential_of(power, s.net_named(102, "L1")).expect("a group for the L1 net");
    assert!(group.nets.iter().any(|n| n.sheet == supply) && group.nets.iter().any(|n| n.sheet == power), "{:?}", group.nets);
    let carried = group.carried().expect("the carried potential");
    assert_eq!((carried.name.as_str(), carried.kind.map(|k| k.value), carried.kind.map(|k| k.origin)), ("L1", Some(PotentialKind::L1), Some(kxmodel::Origin::Estimated)));
    assert!(report.groups.len() >= 5, "L1, L2, L3, N, PE and the control voltage: {}", report.groups.len());
}

#[test]
fn the_session_adapter_reads_the_same_project() {
    let mut s = Sample::open("session");
    let by_hand = s.run();
    let read = kxsdk::checks::check_attributes(&mut s.session).expect("check the project");
    assert_eq!((read.groups.len(), read.findings.len()), (by_hand.groups.len(), 0));
}

#[test]
fn a_pe_terminal_on_the_neutral_net_is_found() {
    let mut s = Sample::open("pe-on-n");
    let n_net = s.net_named(101, "N");
    set_potential(s.sheet(101), n_net, named("N", PotentialKind::N, Some(0.0)));
    // the terminal of the N rail is made a PE terminal
    let terminal = s.terminal_with_pin(101, "N");
    s.edit(terminal, |i| i.terminal = Some(Known::set(TerminalKind::PE)));

    let report = s.run();
    let found: Vec<_> = report.findings.iter().filter(|f| f.rule == AttrRule::PotentialClash).collect();
    assert_eq!(found.len(), 1, "{:?}", report.findings);
    assert!(found[0].text.contains("N und PE") || found[0].text.contains("PE und N"), "{}", found[0].text);
    assert_eq!(found[0].objs.len(), 2, "the net and the terminal: {:?}", found[0].objs);
    assert!(found[0].objs.iter().all(|o| o.sheet == s.id(101)));
}

#[test]
fn l1_on_one_sheet_and_n_on_the_other_clash_across_the_break_points() {
    let mut s = Sample::open("l1-on-n");
    let (supply_l1, power_l1) = (s.net_named(101, "L1"), s.net_named(102, "L1"));
    // the supply sheet sets L1 where the power sheet's net continues; the power sheet says N for it
    set_potential(s.sheet(101), supply_l1, named("L1", PotentialKind::L1, None));
    set_potential(s.sheet(102), power_l1, named("N", PotentialKind::N, None));

    let report = s.run();
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    let f = &report.findings[0];
    assert_eq!(f.rule, AttrRule::PotentialClash);
    assert!(f.text.contains("L1 und N") && f.text.contains("Blätter 101, 102"), "{}", f.text);
    let sheets: Vec<SheetId> = f.objs.iter().map(|o| o.sheet).collect();
    assert!(sheets.contains(&s.id(101)) && sheets.contains(&s.id(102)), "{sheets:?}");
}

#[test]
fn a_24_v_potential_on_a_230_v_net_is_a_voltage_mix() {
    let mut s = Sample::open("voltage");
    let (supply_l1, power_l1) = (s.net_named(101, "L1"), s.net_named(102, "L1"));
    // only the voltages are set; kind and name stay what the import estimated
    let with_volts = |name: &str, kind: PotentialKind, v: f64| Potential { name: Known::stored(name.into()), kind: Known::estimated(kind), volts: Some(Known::set(v)) };
    set_potential(s.sheet(101), supply_l1, with_volts("L1", PotentialKind::L1, 230.0));
    set_potential(s.sheet(102), power_l1, with_volts("+24V", PotentialKind::DcPlus, 24.0));

    let report = s.run();
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert_eq!(report.findings[0].rule, AttrRule::VoltageMix);
    assert!(report.findings[0].text.contains("24 V und 230 V"), "{}", report.findings[0].text);
}

/// The sensor -104R2 on sheet 104 wired to the PLC module -103A2 on sheet 103 (as a break point pair would), with the
/// sensor's signal and the module's channel as given.
fn sensor_on_module(tag: &str, signal: Signal, class: IoClass) -> Vec<AttrFinding> {
    let mut s = Sample::open(tag);
    let (sensor, module) = (s.placement_by_tag(104, "-104R2"), s.placement_by_tag(103, "-103A2"));
    let (sensor_net, channel_net) = (s.net_of_pin(104, sensor, true), s.net_of_pin(103, module, false));
    s.link((104, sensor_net), (103, channel_net), 9001);
    s.edit(sensor, |i| i.channel = Some(ChannelAttrs { signal: Some(Known::set(signal)), ..Default::default() }));
    s.edit(module, |i| i.channel = Some(ChannelAttrs { address: Some(Known::stored("AS1.Slot11.DI00".into())), class: Some(Known::set(class)), signal: None }));
    s.run().findings
}

#[test]
fn a_4_20_ma_sensor_wired_to_a_digital_input_is_found() {
    let found = sensor_on_module("signal-wrong", Signal::Ma4to20, IoClass::Di);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].rule, AttrRule::SignalMismatch);
    assert!(found[0].text.contains("4–20 mA") && found[0].text.contains("-104R2") && found[0].text.contains("Digitaleingang"), "{}", found[0].text);
    let pages: Vec<i64> = found[0].objs.iter().map(|o| o.page).collect();
    assert_eq!(pages, vec![104, 103], "the sensor's pin and the module's pin");
}

#[test]
fn the_same_sensor_on_an_analogue_input_is_fine() {
    let found = sensor_on_module("signal-right", Signal::Ma4to20, IoClass::Ai);
    assert!(found.is_empty(), "{found:?}");
}
