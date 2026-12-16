use crate::assign::{auto_assign, check_use, AutoOptions, Demand};
use crate::catalog::{Catalog, Filter};
use crate::check::{check, CheckContext, Severity, Wired};
use crate::layout::layout;
use crate::model::{ModuleKind, Role};
use crate::project::{ChannelUse, Placed, PlcProject, Station};
use crate::selftest::selftest;
use crate::signal::{IoClass, Signal};

fn cat() -> &'static Catalog {
    Catalog::bundled()
}

fn pcd3(modules: &[(u16, &str)]) -> Station {
    Station {
        id: 1,
        tag: "-A1".into(),
        family: "saia.pcd3".into(),
        head: "PCD3.M5540".into(),
        modules: modules.iter().map(|(s, t)| Placed { slot: *s, typ: (*t).into(), ..Default::default() }).collect(),
        ..Default::default()
    }
}

fn use_(slot: u16, ch: &str, dp: &str, class: IoClass, signal: Option<Signal>) -> ChannelUse {
    ChannelUse { slot, channel: ch.into(), dp: dp.into(), class: Some(class), signal, ..Default::default() }
}

fn codes(p: &PlcProject, ctx: &CheckContext) -> Vec<&'static str> {
    check(cat(), p, ctx).into_iter().filter(|f| f.severity != Severity::Info).map(|f| f.code).collect()
}

#[test]
fn bundled_records_load_and_pass_the_selftest() {
    let c = cat();
    assert!(c.len() >= 100, "nur {} Datensätze", c.len());
    let mut bad = Vec::new();
    for m in c.all() {
        for p in selftest(m) {
            bad.push(format!("{}: {p}", m.typ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // every family has heads
    for fam in ["saia.pcd3", "saia.pcd2", "saia.pcd1", "saia.eline"] {
        assert!(!c.heads(fam).is_empty(), "{fam} ohne CPU/RIO");
    }
}

#[test]
fn w340_is_as_in_the_data_sheet() {
    let m = cat().get("pcd3.w340").unwrap();
    let t: Vec<(&str, &str)> = m.terminals.iter().map(|t| (t.id.as_str(), t.label.as_str())).collect();
    assert_eq!(t.len(), 10);
    assert_eq!(t[0], ("0", "E0"));
    assert_eq!(t[8], ("8", "COM"));
    assert_eq!(t[9], ("9", "-"));
    let e3 = m.channel("E3").unwrap();
    assert_eq!(e3.terminal_ids(), vec!["3"]);
    assert_eq!(e3.reference, vec!["8"]);
    assert_eq!(e3.options_for(Signal::Pt1000)[0].key, "T");
    assert_eq!(e3.options_for(Signal::Ma4to20)[0].key, "C");
    assert_eq!(m.bus_vplus, Some(20));
    assert_eq!(m.source.doc, "31-637");
}

#[test]
fn changeover_relays_keep_their_terminal_roles() {
    let m = cat().get("PCD3.A251").unwrap();
    let a1 = m.channel("A1").unwrap();
    let role = |r: Role| a1.terminals.iter().find(|t| t.role == r).map(|t| t.terminal.as_str());
    assert_eq!(role(Role::Break), Some("3"));
    assert_eq!(role(Role::Make), Some("4"));
    assert_eq!(role(Role::Common), Some("5"));
    let a7 = m.channel("A7").unwrap();
    assert_eq!(a7.terminals.len(), 2);
    // E-Line relay with three terminals on X7
    let g = cat().get("PCD1.G5020-A20").unwrap();
    assert_eq!(g.channel("RL1").unwrap().terminal_ids(), vec!["X7.3", "X7.4", "X7.5"]);
}

#[test]
fn search_finds_by_words_and_counts() {
    let f = Filter { family: Some("saia.pcd3".into()), ..Default::default() };
    let hits: Vec<&str> = cat().search("8 ai pt1000", &f).iter().map(|m| m.typ.as_str()).collect();
    assert!(hits.contains(&"PCD3.W340") && hits.contains(&"PCD3.W360") && hits.contains(&"PCD3.W220"), "{hits:?}");
    assert!(!hits.iter().any(|t| t.starts_with("PCD2.")), "{hits:?}");
    assert_eq!(cat().search("pcd3.w340", &Filter::default())[0].typ, "PCD3.W340");
    // a PCD1 station takes PCD2 modules
    let f1 = Filter { family: Some("saia.pcd1".into()), kind: Some(ModuleKind::Io), ..Default::default() };
    let p1 = cat().search("relais", &f1);
    assert!(!p1.is_empty() && p1.iter().all(|m| m.family == "saia.pcd2"));
    // discontinued only on request
    assert!(cat().search("PCD3.E112", &Filter::default()).is_empty());
    assert_eq!(cat().search("PCD3.E112", &Filter { with_old: true, ..Default::default() }).len(), 1);
}

#[test]
fn slots_and_base_addresses() {
    let mut st = pcd3(&[]);
    st.holders = vec!["PCD3.C100".into(), "PCD3.C100".into()];
    let l = layout(cat(), &st);
    assert_eq!(l.slot_count(), 12);
    assert_eq!(l.slot(4).unwrap().base, Some(64));
    st.holders.push("PCD3.C100".into());
    let l = layout(cat(), &st);
    assert_eq!(l.slot(15).unwrap().base, Some(240));
    assert_eq!(l.units.len(), 4);
}

#[test]
fn wrong_assignments_are_refused() {
    let mut st = pcd3(&[(0, "PCD3.W340"), (1, "PCD3.W300"), (2, "PCD3.W600"), (3, "PCD3.A400")]);
    // an AO data point on an analogue input
    let f = check_use(cat(), &st, 0, "E0", Some(IoClass::Ao), Some(Signal::V0to10));
    assert!(f.iter().any(|f| f.code == "PLC013" && f.severity == Severity::Error), "{f:?}");
    // Pt1000 on a 0–10 V module
    let f = check_use(cat(), &st, 1, "E0", Some(IoClass::Ai), Some(Signal::Pt1000));
    assert!(f.iter().any(|f| f.code == "PLC014"), "{f:?}");
    // Pt1000 on W340 without jumper: error with a fix
    let f = check_use(cat(), &st, 0, "E3", Some(IoClass::Ai), Some(Signal::Pt1000));
    let j = f.iter().find(|f| f.code == "PLC015").expect("Brücke fehlt");
    assert!(j.fix.as_ref().unwrap().arg.contains("stellung=T"));
    // jumper on V: still wrong; on T: fine
    st.modules[0].config.insert("E3".into(), "V".into());
    assert!(check_use(cat(), &st, 0, "E3", Some(IoClass::Ai), Some(Signal::Pt1000)).iter().any(|f| f.code == "PLC015"));
    st.modules[0].config.insert("E3".into(), "T".into());
    assert!(check_use(cat(), &st, 0, "E3", Some(IoClass::Ai), Some(Signal::Pt1000)).is_empty());
    // 4–20 mA on C
    st.modules[0].config.insert("E4".into(), "C".into());
    assert!(check_use(cat(), &st, 0, "E4", Some(IoClass::Ai), Some(Signal::Ma4to20)).is_empty());
    // unknown channel and empty slot
    assert_eq!(check_use(cat(), &st, 3, "A9", Some(IoClass::Do), None)[0].code, "PLC010");
    assert_eq!(check_use(cat(), &st, 5, "E0", Some(IoClass::Di), None)[0].code, "PLC010");
    // a 24 VDC transistor output cannot switch 230 VAC, a relay can
    let rel = pcd3(&[(0, "PCD3.A200")]);
    assert!(check_use(cat(), &rel, 0, "A1", Some(IoClass::Do), Some(Signal::Di230Ac)).is_empty());
    assert!(check_use(cat(), &st, 3, "A1", Some(IoClass::Do), Some(Signal::Di230Ac)).iter().any(|f| f.code == "PLC014"));
    // a 24 VDC actuator on a transistor output is fine
    assert!(check_use(cat(), &st, 3, "A1", Some(IoClass::Do), Some(Signal::Di24)).is_empty());
}

#[test]
fn double_use_and_missing_channels_are_found() {
    let mut st = pcd3(&[(0, "PCD3.E110")]);
    st.uses = vec![use_(0, "E0", "L01.PU01.B01", IoClass::Di, None), use_(0, "E0", "L01.PU02.B01", IoClass::Di, None), use_(0, "E1", "L01.PU01.B01", IoClass::Di, None)];
    let p = PlcProject { stations: vec![st] };
    let demands = vec![Demand { dp: "L01.PU03.B01".into(), device: "PU03".into(), class: IoClass::Di, signal: None, text: "Betrieb".into() }];
    let c = codes(&p, &CheckContext { demands: &demands, ..Default::default() });
    assert!(c.contains(&"PLC011"), "{c:?}");
    assert!(c.contains(&"PLC012"), "{c:?}");
    assert!(c.contains(&"PLC021"), "{c:?}");
}

#[test]
fn a_card_with_fewer_free_channels_than_wanted_is_named() {
    let mut st = pcd3(&[(0, "PCD3.E110"), (1, "PCD3.E110")]);
    st.uses = (0..7).map(|i| use_(0, &format!("E{i}"), &format!("L01.PU0{i}.B01"), IoClass::Di, None)).collect();
    let p = PlcProject { stations: vec![st] };
    let f = check(cat(), &p, &CheckContext { spare_channels: Some(2), ..Default::default() });
    let low: Vec<_> = f.iter().filter(|f| f.code == "PLC020").collect();
    assert_eq!(low.len(), 1, "only the card in use: {f:?}");
    assert_eq!(low[0].message, "-A1 Steckplatz 0: 7 von 8 Kanälen belegt, 2 sollen frei bleiben.");
    assert!(check(cat(), &p, &CheckContext { spare_channels: Some(1), ..Default::default() }).iter().all(|f| f.code != "PLC020"));
}

#[test]
fn a_channel_with_a_data_point_nobody_has_is_found_only_when_the_points_are_known() {
    let mut st = pcd3(&[(0, "PCD3.E110")]);
    st.uses = vec![use_(0, "E0", "L01.PU01.B01", IoClass::Di, None), use_(0, "E1", "L01.PU09.B01", IoClass::Di, None)];
    let p = PlcProject { stations: vec![st] };
    let demands = vec![Demand { dp: "L01.PU01.B01".into(), device: "PU01".into(), class: IoClass::Di, signal: None, text: "Betrieb".into() }];
    let f = check(cat(), &p, &CheckContext { demands: &demands, points_known: true, ..Default::default() });
    let gone: Vec<_> = f.iter().filter(|f| f.code == "PLC027").collect();
    assert_eq!(gone.len(), 1, "{f:?}");
    assert_eq!((gone[0].channel.as_deref(), gone[0].dp.as_deref(), gone[0].severity), (Some("E1"), Some("L01.PU09.B01"), Severity::Warning));
    assert!(!codes(&p, &CheckContext { demands: &demands, ..Default::default() }).contains(&"PLC027"), "without the points nothing is known to be gone");
}

#[test]
fn w340_rules_on_unused_channels() {
    let mut st = pcd3(&[(0, "PCD3.W340")]);
    st.modules[0].config.insert("E0".into(), "T".into());
    st.modules[0].config.insert("E1".into(), "T".into());
    st.modules[0].config.insert("E2".into(), "C".into());
    st.uses = vec![use_(0, "E0", "L01.TF21.X01", IoClass::Ai, Some(Signal::Pt1000))];
    let p = PlcProject { stations: vec![st] };
    let f = check(cat(), &p, &CheckContext::default());
    // E1 on T without sensor: error; E3..E7 not set: warning; E2 on C: fine; E0 used: fine
    assert!(f.iter().any(|f| f.code == "PLC016" && f.severity == Severity::Error && f.channel.as_deref() == Some("E1")));
    let warn: Vec<_> = f.iter().filter(|f| f.code == "PLC016" && f.severity == Severity::Warning).collect();
    assert_eq!(warn.len(), 1, "eine Warnung je Modul");
    assert!(warn[0].message.contains("E3, E4, E5, E6, E7"), "{}", warn[0].message);
    assert!(!warn[0].message.contains("E0") && !warn[0].message.contains("E1") && !warn[0].message.contains("E2"));
    assert!(warn[0].fix.as_ref().unwrap().arg.contains("kanal=E3,E4,E5,E6,E7;stellung=C"));
}

#[test]
fn watchdog_rules() {
    let mut st = pcd3(&[(15, "PCD3.W340"), (14, "PCD3.E110")]);
    st.holders = vec!["PCD3.C100".into(); 3];
    let p = PlcProject { stations: vec![st.clone()] };
    assert!(codes(&p, &CheckContext::default()).contains(&"PLC006"));
    // a digital 16-channel module on base 240: input 255 is not usable
    st.modules = vec![Placed { slot: 15, typ: "PCD3.E160".into(), ..Default::default() }];
    let f = check_use(cat(), &st, 15, "E15", Some(IoClass::Di), None);
    assert!(f.iter().any(|f| f.code == "PLC007"), "{f:?}");
    assert!(check_use(cat(), &st, 15, "E14", Some(IoClass::Di), None).iter().all(|f| f.code != "PLC007"));
}

#[test]
fn holders_need_an_amplifier_after_five_c100() {
    let mut st = pcd3(&[]);
    st.holders = vec!["PCD3.C100".into(); 6];
    let p = PlcProject { stations: vec![st.clone()] };
    assert!(codes(&p, &CheckContext::default()).contains(&"PLC005"));
    st.holders[5] = "PCD3.C200".into();
    let p = PlcProject { stations: vec![st] };
    assert!(!codes(&p, &CheckContext::default()).contains(&"PLC005"));
}

#[test]
fn modules_must_fit_the_family_and_the_slots() {
    let st = pcd3(&[(0, "PCD2.E110"), (1, "PCD3.E110"), (1, "PCD3.A400"), (9, "PCD3.A400")]);
    let p = PlcProject { stations: vec![st] };
    let c = codes(&p, &CheckContext::default());
    for code in ["PLC004", "PLC003", "PLC002"] {
        assert!(c.contains(&code), "{code} fehlt in {c:?}");
    }
    // PCD1 takes PCD2 modules
    let st = Station {
        id: 2,
        tag: "-A2".into(),
        family: "saia.pcd1".into(),
        head: "PCD1.M2160".into(),
        modules: vec![Placed { slot: 0, typ: "PCD2.W340".into(), ..Default::default() }],
        ..Default::default()
    };
    let p = PlcProject { stations: vec![st] };
    assert!(!codes(&p, &CheckContext::default()).contains(&"PLC004"));
}

#[test]
fn bus_current_is_summed_per_unit() {
    let mut c = cat().clone();
    let mut big = c.get("PCD2.W610").unwrap().clone();
    big.typ = "TEST.BIG".into();
    big.bus_5v = Some(800);
    c.insert(big);
    let st = Station {
        id: 1,
        tag: "-A1".into(),
        family: "saia.pcd2".into(),
        head: "PCD2.M5540".into(),
        modules: vec![Placed { slot: 0, typ: "TEST.BIG".into(), ..Default::default() }, Placed { slot: 1, typ: "TEST.BIG".into(), ..Default::default() }],
        ..Default::default()
    };
    let p = PlcProject { stations: vec![st] };
    let f = check(&c, &p, &CheckContext::default());
    assert!(f.iter().any(|f| f.code == "PLC008" && f.message.contains("1600 mA")), "{f:?}");
}

#[test]
fn automatic_assignment_sets_jumpers_and_keeps_the_reserve() {
    let st = pcd3(&[(0, "PCD3.W340"), (1, "PCD3.W600"), (2, "PCD3.E110"), (3, "PCD3.A400")]);
    let p = PlcProject { stations: vec![st] };
    let d = |dp: &str, class, signal| Demand { dp: dp.into(), device: String::new(), class, signal, text: String::new() };
    let demands = vec![
        d("L01.TF21.X01", IoClass::Ai, Some(Signal::Pt1000)),
        d("L01.PT21.X01", IoClass::Ai, Some(Signal::Ma4to20)),
        d("L01.RV21.Y01", IoClass::Ao, Some(Signal::V0to10)),
        d("L01.PU21.B01", IoClass::Di, Some(Signal::Contact)),
        d("L01.PU21.S01", IoClass::Do, Some(Signal::Di24)),
    ];
    let (props, missing) = auto_assign(cat(), &p, 1, &demands, &AutoOptions::default());
    assert!(missing.is_empty(), "{missing:?}");
    let get = |dp: &str| props.iter().find(|x| x.dp == dp).unwrap();
    assert_eq!((get("L01.TF21.X01").slot, get("L01.TF21.X01").config.as_deref()), (0, Some("T")));
    assert_eq!(get("L01.PT21.X01").config.as_deref(), Some("C"));
    assert_eq!(get("L01.RV21.Y01").slot, 1);
    assert_eq!(get("L01.PU21.B01").slot, 2);
    assert_eq!(get("L01.PU21.S01").slot, 3);
    // a Pt1000 sensor never lands on the 0–10 V output module or on an input set to V
    let many: Vec<Demand> = (0..9).map(|i| d(&format!("L01.TF{i:02}.X01"), IoClass::Ai, Some(Signal::Pt1000))).collect();
    let (props, missing) = auto_assign(cat(), &p, 1, &many, &AutoOptions::default());
    assert_eq!(props.len(), 8);
    assert_eq!(missing.len(), 1);
    // four free channels on the 8-channel card leave four to assign; more spare channels than the card has leave none
    let (props, missing) = auto_assign(cat(), &p, 1, &many, &AutoOptions { spare_channels: 4, set_config: true });
    assert_eq!(props.len(), 4);
    assert!(missing[0].1.contains("4 je Karte bleiben frei"), "{missing:?}");
    let (props, _) = auto_assign(cat(), &p, 1, &many, &AutoOptions { spare_channels: 32, set_config: true });
    assert!(props.is_empty());
}

#[test]
fn eline_station_without_slots() {
    let st = Station {
        id: 3,
        tag: "-A3".into(),
        family: "saia.eline".into(),
        head: "PCD1.G5020-A20".into(),
        bus_addr: Some(11),
        uses: vec![
            use_(0, "DI0", "L01.PU01.B01", IoClass::Di, Some(Signal::Contact)),
            use_(0, "AI3", "L01.TF01.X01", IoClass::Ai, Some(Signal::Pt1000)),
            use_(0, "RL0", "L01.PU01.S01", IoClass::Do, Some(Signal::Di230Ac)),
            use_(0, "RL1", "L01.RV01.Y01", IoClass::Ao, Some(Signal::V0to10)),
        ],
        ..Default::default()
    };
    let p = PlcProject { stations: vec![st] };
    let f = check(cat(), &p, &CheckContext::default());
    let errors: Vec<_> = f.iter().filter(|f| f.severity == Severity::Error).collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!((errors[0].code, errors[0].channel.as_deref()), ("PLC013", Some("RL1")));
    assert!(layout(cat(), &p.stations[0]).rio);
}

#[test]
fn wiring_against_assignment() {
    let mut st = pcd3(&[(0, "PCD3.E110")]);
    st.uses = vec![ChannelUse { slot: 0, channel: "E0".into(), dp: "L01.PU01.B01".into(), device: "-K1".into(), class: Some(IoClass::Di), ..Default::default() }];
    let p = PlcProject { stations: vec![st] };
    let wired = vec![Wired { station: 1, slot: 0, channel: "E0".into(), device: "-K2".into() }, Wired { station: 1, slot: 0, channel: "E1".into(), device: "-K3".into() }];
    let f = check(cat(), &p, &CheckContext { wired: &wired, ..Default::default() });
    assert!(f.iter().any(|f| f.code == "PLC024" && f.severity == Severity::Warning && f.message.contains("-K2")));
    assert!(f.iter().any(|f| f.code == "PLC024" && f.severity == Severity::Info && f.channel.as_deref() == Some("E1")));
}

#[test]
fn article_texts_become_signals() {
    for (t, s) in [
        ("0…10 V", Signal::V0to10),
        ("0-10V", Signal::V0to10),
        ("2–10 V", Signal::V0to10),
        ("4 - 20 mA", Signal::Ma4to20),
        ("Pt 1000", Signal::Pt1000),
        ("Ni1000 L&S", Signal::Ni1000Ls),
        ("NTC 10k", Signal::Ntc10k),
        ("potentialfrei", Signal::Contact),
        ("24 VDC", Signal::Di24),
        ("230 VAC", Signal::Di230Ac),
        ("±10 V", Signal::Vpm10),
    ] {
        assert_eq!(Signal::parse_loose(t), Some(s), "{t}");
    }
    assert_eq!(Signal::parse_loose("Modbus"), None);
    assert!(Signal::Ma0to20.covers(Signal::Ma4to20));
    assert!(!Signal::V0to10.covers(Signal::Pt1000));
}

#[test]
fn data_format_errors_name_the_module() {
    let bad = r#"{"hersteller":"X","quellen":{"q":{"doc":"1"}},"module":[{"typ":"T1","familie":"saia.pcd3","art":"ea","titel":"t","quelle":"q","seite":"1","klemmen":"0:E0 0:E1","kanaele":[]}]}"#;
    let mut c = Catalog::default();
    let e = c.add_json(bad).unwrap_err();
    assert!(e.contains("T1") && e.contains("doppelt"), "{e}");
    let bad = r#"{"hersteller":"X","quellen":{"q":{"doc":"1"}},"module":[{"typ":"T2","familie":"saia.pcd3","art":"ea","titel":"t","quelle":"q","seite":"1","klemmen":"0:E0","kanaele":[{"art":"AI","namen":"E0","bezug":"COM","signale":["0-10V"]}]}]}"#;
    assert!(c.add_json(bad).unwrap_err().contains("Bezugsklemme"));
}

#[test]
fn communication_modules_ports_and_slot_rules() {
    let m = cat().get("PCD3.F215").unwrap();
    assert_eq!(m.kind, ModuleKind::Comm);
    assert_eq!(m.terminal("X0.1").unwrap().label, "Rx-Tx");
    assert_eq!(m.terminal("X0.2").unwrap().label, "/Rx-/Tx");
    // port x.1 takes its labels from the plugged PCD7.F1xxS
    let mut set = std::collections::BTreeMap::new();
    assert_eq!(m.terminal_label("X1.1", &set).as_deref(), Some("nc"));
    set.insert("port_x1".to_string(), "PCD7.F121S RS-232".to_string());
    assert_eq!(m.terminal_label("X1.1", &set).as_deref(), Some("TxD"));
    // F1xx only on slot 0, F2xx on 0..3, not on a holder
    let mut st = pcd3(&[(1, "PCD3.F110"), (2, "PCD3.F215"), (3, "PCD3.R562")]);
    st.holders = vec!["PCD3.C100".into()];
    st.modules.push(Placed { slot: 5, typ: "PCD3.F221".into(), ..Default::default() });
    let p = PlcProject { stations: vec![st.clone()] };
    let f = check(cat(), &p, &CheckContext::default());
    let slots: Vec<Option<u16>> = f.iter().filter(|f| f.code == "PLC025").map(|f| f.slot).collect();
    assert_eq!(slots, vec![Some(1), Some(5)], "{f:?}");
    // the RS-485 termination must be decided
    assert!(f.iter().any(|f| f.code == "PLC026" && f.slot == Some(2) && f.message.contains("Abschlusswiderstand")));
    st.modules[1].settings.insert("abschluss_x.0".into(), "geschlossen".into());
    st.modules[1].settings.insert("port_x1".into(), "PCD7.F999S".into());
    let p = PlcProject { stations: vec![st] };
    let f = check(cat(), &p, &CheckContext::default());
    assert!(!f.iter().any(|f| f.code == "PLC026" && f.slot == Some(2) && f.message.contains("Abschlusswiderstand")));
    assert!(f.iter().any(|f| f.code == "PLC026" && f.severity == Severity::Error && f.message.contains("F999S")));
}

#[test]
fn dip_switch_positions_are_named() {
    let w = cat().get("PCD3.W525").unwrap();
    let e0 = w.channel("E0").unwrap();
    let o = e0.options_for(Signal::Pt1000)[0];
    assert_eq!(o.key, "Temperatur/Widerstand");
    assert_eq!(o.detail, "DIP 1 ein, 2 aus, 3 ein, 4 aus");
    assert_eq!(e0.options_for(Signal::Ma4to20)[0].detail, "DIP 1 aus, 2 ein, 3 aus, 4 aus");
    assert!(cat().get("PCD3.W340").unwrap().channel("E1").unwrap().option("T").unwrap().detail.contains("Werkseinstellung"));
    // every I/O module now has its terminals
    let missing: Vec<&str> = cat().all().iter().filter(|m| !m.incomplete.is_empty()).map(|m| m.typ.as_str()).collect();
    assert!(missing.is_empty(), "{missing:?}");
}
