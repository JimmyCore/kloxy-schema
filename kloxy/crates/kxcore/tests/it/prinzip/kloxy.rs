//! The principle commands that work through the model of a kloxy project (rename, typical, link, chain, follow-up of the text
//! group): the answers, the sheets and the plant model, one undo step each. The project is the sample opened as its kloxy twin.

use kxcatalog::{Author, Catalog};
use kxcore::{exec, exec_arg, CommandOut, Workspace};
use kxmodel::PlacementId;

/// The principle sheet of the sample.
const PAGE: i64 = 100;

/// The sample as a kloxy project.
fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("prk-{tag}"));
    let k = Workspace::open(p.path());
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    (k, p)
}

/// Catalog with the 18 start units: the folder to hold and the command argument.
fn catalog(tag: &str) -> (kxtest::Temp, String) {
    let temp = kxtest::Temp::new(&format!("prk-cat-{tag}"));
    let dir = temp.join("katalog");
    assert_eq!(Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap(), 18);
    let arg = format!("katalog={}", dir.display());
    (temp, arg)
}

/// Runs a command with its argument.
fn run(w: &mut Workspace, cmd: &str, arg: &str) -> CommandOut {
    exec_arg(w, cmd, Some(arg))
}

/// What the sheets show: drawing order and the text of every free text and device field.
fn shown(w: &Workspace) -> Vec<(i64, Vec<kxmodel::ElementId>, Vec<String>)> {
    w.doc
        .page_nums()
        .into_iter()
        .map(|n| {
            let m = w.doc.model(n).unwrap();
            let texts = m.dev_texts().map(|t| t.text.clone()).chain(m.texts.iter().map(|t| t.text.clone())).collect();
            (n, m.order.clone(), texts)
        })
        .collect()
}

/// A free spot beside the drawing of the principle sheet.
fn free_spot(w: &Workspace) -> [f64; 2] {
    let m = w.doc.model(PAGE).unwrap();
    let mut b = [f64::MAX, f64::MAX];
    for id in m.order.iter().filter(|id| !m.form.contains(id)) {
        if let Some(r) = w.doc.obj_rect(PAGE, *id) {
            b = [b[0].min(r[0]), b[1].min(r[1])];
        }
    }
    [b[0] - 200.0, b[1] - 150.0]
}

#[test]
fn a_unit_is_renamed_and_its_title_follows() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("rename");
    let (_cat, ca) = catalog("rename");
    // a unit gets its column title, then a new number and name; the title follows
    let r = run(&mut k, "pr.aggregate", &format!("typ=PU;name=Pumpe;anlage=L01;blatt=105;spalte=1;{ca}"));
    assert!(r.ok, "{}", r.message);
    let id = k.doc.plant_model().unwrap().aggregates.last().unwrap().id;
    let r = run(&mut k, "pr.rename", &format!("id={id};nummer=7;name=Ladepumpe"));
    assert!(r.ok && r.message.contains("Umbenannt"), "{}", r.message);
    let titles = kxsdk::api::plant::sheets::page_functions(k.doc.store().unwrap(), 105);
    assert!(titles.iter().any(|t| t.title == "PU007 Ladepumpe"), "{titles:?}");
    for arg in ["id=9999;nummer=1".to_string(), format!("id={id};nummer=abc"), "nummer=3".to_string()] {
        assert!(!run(&mut k, "pr.rename", &arg).ok, "{arg}");
    }
    // the model goes back and forth with the step
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(k.doc.plant_model().unwrap().get(id).map(|a| (a.num.as_str(), a.name.as_str())), Some(("001", "Pumpe")));
    assert!(exec(&mut k, "edit.redo").ok);
    assert_eq!(k.doc.plant_model().unwrap().get(id).map(|a| (a.num.as_str(), a.name.as_str())), Some(("007", "Ladepumpe")));
}

#[test]
fn a_typical_is_placed_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("typical");
    let at = free_spot(&k);
    let id = kxsdk::api::principle::typical::all().first().expect("a typical").meta.id.clone();
    let start = shown(&k);
    for arg in [format!("typ=NIX;blatt={PAGE}"), format!("typ={id};blatt=102;anlage=L01"), format!("typ={id};blatt={PAGE};x=abc;y=1;anlage=L01")] {
        assert!(!run(&mut k, "pr.typical", &arg).ok, "{arg}");
    }
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo);
    let r = run(&mut k, "pr.typical", &format!("typ={id};blatt={PAGE};anlage=L01;x={};y={}", at[0], at[1]));
    assert!(r.ok && r.changed.contains(&PAGE), "{}", r.message);
    assert_ne!(shown(&k), start);
    // the tool places it by a click, like the command
    assert!(exec_arg(&mut k, "tool.typical", Some(&format!("{id};anlage=L01"))).ok);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo);
}

/// A principle symbol of the sample that no device carries.
fn bare_symbol(w: &Workspace) -> (kxmodel::ElementId, PlacementId) {
    let m = w.doc.model(PAGE).unwrap();
    let d = m.devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).expect("a principle symbol without a device");
    (d.symbol, d.placement.unwrap())
}

#[test]
fn a_principle_symbol_is_linked_given_an_aks_and_unlinked() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("link");
    let (element, sym) = bare_symbol(&k);
    let start = shown(&k);
    k.select_ids(PAGE, [element]);
    // an AKS on a symbol without a device gives it a text group
    let r = run(&mut k, "pr.assign", "aks=L01.PU01");
    assert!(r.ok, "{}", r.message);
    assert!(k.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.sym == sym && l.aks == "L01.PU01"));
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo);
    // the link with a device of the circuit diagram
    for arg in ["bmk=".to_string(), "bmk=-NIRGENDS".to_string(), "aktion=entfernen".to_string()] {
        assert!(!run(&mut k, "pr.link", &arg).ok, "{arg}");
    }
    k.select_ids(PAGE, [element]);
    let r = run(&mut k, "pr.link", "bmk=-102Q2");
    assert!(r.ok && r.message.contains("verknüpft"), "{}", r.message);
    let devs = k.doc.devices();
    let master = devs.placement(sym).and_then(|p| p.master).expect("the symbol is a part of the device");
    assert_eq!(devs.placement(master).map(|p| p.page), Some(102));
    assert!(k.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.sym == sym && l.native));
    let r = run(&mut k, "pr.link", "bmk=-102Q2");
    assert!(r.ok && r.message.contains("Schon"), "{}", r.message);
    let r = run(&mut k, "pr.link", "aktion=entfernen");
    assert!(r.ok, "{}", r.message);
    assert!(k.doc.devices().placement(sym).is_some_and(|p| p.master.is_none()));
    for _ in 0..2 {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo, "one undo step each");
}

#[test]
fn a_chain_is_drawn_from_a_principle_symbol_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("chain");
    assert!(!k.doc.field_devices().is_empty(), "field devices in the libraries");
    let (_, sym) = bare_symbol(&k);
    let start = shown(&k);
    let paper = k.doc.header(105).unwrap().paper;
    let (x, y) = (paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7);
    for arg in [format!("prinzip={PAGE}:999999;blatt=105;x={x};y={y}"), format!("prinzip=102:{sym};blatt=105;x={x};y={y}")] {
        let r = run(&mut k, "pr.chain", &arg);
        assert!(!r.ok, "{arg}: {}", r.message);
    }
    let arg = format!("prinzip={PAGE}:{sym};aks=L01.TF11;blatt=105;x={x};y={y}");
    let r = run(&mut k, "pr.chain", &arg);
    assert!(r.ok && r.message.contains("Kette L01.TF11"), "{}", r.message);
    let master = k.doc.devices().placement(sym).and_then(|p| p.master).expect("the symbol belongs to the new device");
    assert_eq!(k.doc.devices().placement(master).map(|p| p.page), Some(105));
    assert!(k.doc.devices().placement(master).is_some_and(|p| p.texts.iter().any(|t| t.0 == 3 && t.1 == "L01.TF11")));
    let r = run(&mut k, "pr.chain", &format!("prinzip={PAGE}:{sym}"));
    assert!(!r.ok && r.message.contains("gehört schon"), "{}", r.message);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo, "one undo step");
}

#[test]
fn the_text_group_follows_a_moved_symbol_in_the_step_of_the_move() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("follow");
    let label = k.doc.plant_model().unwrap().princ_labels.iter().find(|l| !l.native && !l.aks.is_empty()).expect("a text group").clone();
    let element = k.doc.model(PAGE).unwrap().devices.iter().find(|d| d.placement == Some(label.sym)).expect("its symbol").symbol;
    let (start, plant0) = (shown(&k), k.doc.plant_model().unwrap().into_owned());
    let sheet = k.doc.sheet_id(PAGE).unwrap();
    k.doc.edit(PAGE, |s| s.apply(&kxmodel::edit::Edit::Move { sheet, ids: vec![element], by: [40.0, 0.0], wires: kxmodel::edit::Wires::Stay }).map(|_| ())).expect("moved");
    assert!(k.follow_pending(), "the follow-up has something to write");
    let moved = k.doc.plant_model().unwrap().princ_labels.iter().find(|l| l.sym == label.sym).unwrap().clone();
    assert_eq!(moved.at[0], label.at[0] + 400, "the text group stands where the symbol is");
    // the move and what followed are one undo step
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(shown(&k), start);
    assert_eq!(k.doc.plant_model().as_deref(), Some(&plant0));
    assert!(!k.flags().can_undo, "one step");
}

#[test]
fn trace_from_local_point_and_device_preserves_pin_evidence() {
    check_trace("L01");
    check_trace("H01");
}

fn check_trace(code: &str) {
    use kxproject::{Aggregate, DataPoint, Edit, IoKind, Object, ObjectId, Plant, PointFunction};
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = open(&format!("trace-equipment-{code}"));
    let (_, sym) = bare_symbol(&w);
    let paper = w.doc.header(105).unwrap().paper;
    let (x, y) = (paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7);
    let result = run(&mut w, "pr.chain", &format!("prinzip={PAGE}:{sym};aks={code}.TF11;blatt=105;x={x};y={y}"));
    assert!(result.ok, "{}", result.message);
    assert!(w.project_create().ok);
    let link = w.doc.project.as_mut().unwrap();
    let existing = link.project.objects().plants.iter().find(|(_, p)| p.code == code).map(|(id, _)| id);
    let schematic = Some(link.schematic);
    let mut add = |obj| link.project.apply(&Edit::Add(obj)).unwrap().new.unwrap();
    let plant = existing.unwrap_or_else(|| match add(Object::Plant(Plant { code: code.into(), schematic, ..Default::default() })) {
        ObjectId::Plant(id) => id,
        _ => unreachable!(),
    });
    let agg = add(Object::Aggregate(Aggregate { plant, code: "TF".into(), number: "11".into(), ..Default::default() }));
    let point = add(Object::DataPoint(DataPoint { plant, aggregate: "TF11".into(), function: PointFunction::Measure, io: IoKind::Ai, number: 1, ..Default::default() }));
    let a = w.equipment_context(agg, None).unwrap();
    let b = w.equipment_context(point, None).unwrap();
    assert_eq!(a, b);
    assert_eq!(a["points"][0]["id"], point.code());
    let details = a["details"].as_array().unwrap();
    if code == "H01" {
        assert!(a["gaps"].as_array().unwrap().iter().any(|g| g.as_str().unwrap().starts_with("scope:")));
        assert!(!details.iter().any(|e| e["kind"] == "pin"));
        return;
    }
    let link = w.doc.project.as_mut().unwrap();
    let ObjectId::DataPoint(pid) = point else { unreachable!() };
    let mut changed = link.project.objects().data_points.get(pid).unwrap().clone();
    changed.number = 2;
    link.project.apply(&Edit::Set(point, Object::DataPoint(changed))).unwrap();
    let after = w.equipment_context(point, None).unwrap();
    assert_eq!(after["points"][0]["id"], point.code());
    assert_eq!(after["points"][0]["key"], "L01.TF11.X02");
    assert_eq!(after["details"], a["details"]);
    assert!(details.iter().any(|e| e["kind"] == "pin" && e["page"] == 105), "{a}");
    assert!(details.iter().any(|e| e["kind"] == "port" && e["page"] == PAGE), "{a}");
    let task = w.ai_new_task(1).unwrap();
    w.ai_set_mode(task, "fragen").unwrap();
    let reply = w.ai_tool(task, "read_project", &serde_json::json!({"what":"equipment","of":point.code()})).unwrap();
    assert_eq!(reply.0["items"][0]["aggregate"], "TF11");
    assert_eq!(reply.0["items"][0]["version"], 1);
    assert!(reply.0["revision"]["sheets"].as_array().is_some_and(|s| s.len() == 2));
    let port = details.iter().find(|p| p["kind"] == "port" && p["peers"][0].is_number()).unwrap();
    let mut clause = kxagents::intent::Clause {
        reference: "Hydraulic drawing".into(),
        origin: kxagents::intent::Origin::Clause,
        requirement: kxagents::intent::Requirement::Medium {
            aggregate: agg,
            page: PAGE,
            port: port["pin"].as_u64().unwrap() as u32,
            peer: port["peers"][0].as_u64().unwrap() as u32,
            medium: port["media"][0].as_str().unwrap().into(),
        },
    };
    assert!(w.verify_requirements(std::slice::from_ref(&clause)).is_empty());
    if let kxagents::intent::Requirement::Medium { peer, .. } = &mut clause.requirement {
        *peer = u32::MAX;
    }
    assert_eq!(w.verify_requirements(&[clause]).len(), 1);
    assert!(!w.proposal_open());
}

#[test]
fn remote_equipment_does_not_inherit_local_appearances() {
    use kxproject::{Aggregate, Edit, Object, ObjectId, Plant, Schematic};
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = open("remote-equipment");
    assert!(w.project_create().ok);
    let project = &mut w.doc.project.as_mut().unwrap().project;
    let mut add = |obj| project.apply(&Edit::Add(obj)).unwrap().new.unwrap();
    let ObjectId::Schematic(sheet) = add(Object::Schematic(Schematic { name: "Remote".into(), path: "missing.ewf".into(), ..Default::default() })) else { panic!() };
    let ObjectId::Plant(plant) = add(Object::Plant(Plant { code: "L01".into(), schematic: Some(sheet), ..Default::default() })) else { panic!() };
    let agg = add(Object::Aggregate(Aggregate { plant, code: "TF".into(), number: "11".into(), ..Default::default() }));
    let trace = w.equipment_context(agg, None).unwrap();
    assert!(trace["gaps"].as_array().unwrap().contains(&serde_json::json!("schematic")));
    assert!(trace["pages"].as_array().unwrap().is_empty());
}
