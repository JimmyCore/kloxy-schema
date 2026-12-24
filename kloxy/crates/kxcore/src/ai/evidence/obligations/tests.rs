//! Positive and single-fault controls in disposable copies of both layouts.
use super::*;
use kxproject::{commissioning::ResultRow, feedback::Clause, Edit, Object, PointFunction};

#[test]
fn sourced_controls_require_matching_tests_after_reopen() {
    let _settings = crate::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("scoped-controls");
    let _company = crate::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for family in ["h01", "l01", "k01"] {
        for profile in ["ch", "compact"] {
            let preset = format!("{family}-{profile}");
            let dir = temp.path().join(&preset);
            let file = dir.join("Project.kxs");
            let w = crate::jobs::open_training_copy(temp.path(), &preset, &preset).unwrap();
            let mut p = w.doc.project.as_ref().unwrap().project.clone();
            drop(w);
            let (id, mut plant) = p.objects().plants.iter().next().map(|(id, v)| (id, v.clone())).unwrap();
            let code = plant.code.clone();
            let extra = match family {
                "l01" => Some(("KL003", PointFunction::Feedback)),
                "k01" => Some(("TF001", PointFunction::State)),
                _ => None,
            };
            if let Some((aggregate, function)) = extra {
                p.apply(&Edit::Add(Object::DataPoint(kxproject::DataPoint { plant: id, aggregate: aggregate.into(), function, number: 1, io: function.io(), ..Default::default() }))).unwrap();
            }
            let point = |key: &str| p.objects().data_points.iter().find(|(_, v)| v.key(&code) == key).unwrap().0;
            let mut targets = Vec::new();
            let mut add = |key: &str, kind, signal: &str, value: &str, inputs: &[&str]| {
                let signal = Some(point(signal));
                let clause = Clause {
                    kind: if inputs.is_empty() { Requirement::Setpoint } else { Requirement::Dependency },
                    source: "Public control".into(),
                    expected: value.into(),
                    signal,
                    depends_on: inputs.iter().map(|s| point(s)).collect(),
                    delay: None,
                };
                let name = format!("{code}-{key}");
                targets.push((key.to_owned(), format!("fn-{name}"), value.to_owned()));
                plant.description.functions.push(Function {
                    key: name,
                    kind,
                    point: signal,
                    text: "Test".into(),
                    value: value.into(),
                    min: inputs.is_empty().then_some(0.),
                    max: inputs.is_empty().then_some(if family == "h01" { 80. } else { 1. }),
                    clauses: vec![clause],
                    ..Default::default()
                });
            };
            match family {
                "h01" => add("setpoint", Kind::Setpoint, "H01.TF001.X01", "42", &[]),
                "l01" => {
                    add("stageOrder", Kind::Interlock, "L01.KL003.Y01", "L01.VE001.S01 L01.VE002.S01 L01.KL003.Y01", &["L01.VE001.S01", "L01.VE002.S01"]);
                    add("bypassFeedback", Kind::Interlock, "L01.KL003.R01", "open", &["L01.KL003.Y01"]);
                }
                _ => {
                    add("valveAuthority", Kind::Setpoint, "K01.RV001.Y01", "0.5", &[]);
                    add("demandSource", Kind::Loop, "K01.RV001.Y01", "K01.TF001.B01", &["K01.TF001.B01"]);
                }
            }
            p.apply(&Edit::Set(id.into(), Object::Plant(plant))).unwrap();
            p.save(&dir.join("Project.kxp")).unwrap();
            for (key, name, value) in &targets {
                let verify = |expected| {
                    let cold = Workspace::open(&file);
                    let project = &cold.doc.project.as_ref().unwrap().project;
                    assert_eq!(resolve(&cold, project, family, key).is_some(), expected, "{preset}/{key}");
                };
                verify(false);
                for wrong in [true, false] {
                    let mut w = Workspace::open(&file);
                    let before = w.ga_board(id).unwrap().protocol;
                    let mut after = before.clone();
                    let test = after.tests.iter_mut().find(|t| &t.id == name).unwrap();
                    test.result =
                        ResultRow { state: State::Passed, actual: if wrong { "mismatch".into() } else { value.clone() }, tester: "Fixture".into(), date: "2026-12-18".into(), note: String::new() };
                    let result = w.ga_save(before, after);
                    assert!(result.ok, "{}", result.message);
                    let link = w.doc.project.as_ref().unwrap();
                    link.project.save(&link.file).unwrap();
                    drop(w);
                    verify(!wrong);
                }
            }
        }
    }
}

#[test]
fn saved_bus_evidence_requires_an_address_on_the_pump_and_both_distinct_registers() {
    let _settings = crate::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("pump-connection");
    let _company = crate::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for preset in ["combined-ch", "combined-compact"] {
        let w = crate::jobs::open_training_copy(temp.path(), preset, preset).unwrap();
        let mut p = w.doc.project.as_ref().unwrap().project.clone();
        drop(w);
        let (pump, plant) = p.objects().aggregates.iter().find(|(_, a)| a.tag() == "PU001" && p.objects().plants.get(a.plant).unwrap().code == "H02").map(|(id, a)| (id, a.plant)).unwrap();
        let points = p.objects().data_points.iter().filter(|(_, point)| point.plant == plant && point.aggregate == "PU001").map(|(id, d)| (id, d.clone())).collect::<Vec<_>>();
        let Some(ObjectId::BusSegment(segment)) = p
            .apply(&Edit::Add(Object::BusSegment(kxproject::BusSegment {
                name: "Heat".into(),
                kind: kxproject::BusKind::ModbusRtu,
                terminated_first: true,
                terminated_last: true,
                ..Default::default()
            })))
            .unwrap()
            .new
        else {
            panic!()
        };
        let Some(ObjectId::BusDevice(device)) = p
            .apply(&Edit::Add(Object::BusDevice(kxproject::BusDevice { name: "Pump".into(), segment: Some(segment), aggregate: Some(pump), address: "7".into(), position: 1, ..Default::default() })))
            .unwrap()
            .new
        else {
            panic!()
        };
        for wrong in [false, true] {
            for (id, d) in &points {
                let mut copy = d.clone();
                copy.device = Some(device);
                copy.address = if wrong || copy.code() == "S01" { "40001" } else { "30001" }.into();
                p.apply(&Edit::Set((*id).into(), Object::DataPoint(copy))).unwrap();
            }
            let dir = temp.path().join(preset);
            p.save(&dir.join("Project.kxp")).unwrap();
            let cold = Workspace::open(&dir.join("Project.kxs"));
            assert_eq!(super::super::functions::pump_bus(&cold, &cold.doc.project.as_ref().unwrap().project).is_some(), !wrong);
        }
    }
}
