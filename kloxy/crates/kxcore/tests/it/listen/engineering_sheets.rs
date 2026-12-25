//! The sheets of the sample project are planned in the standard order, without overlap, the same on every run.

use super::engineering_plants::{new_plant, write_catalog};
use kxcatalog::{Author, Bind, Catalog, Meta, PartKind, Typical, TypicalPart};
use std::collections::BTreeMap;

fn typical(id: &str, aggregate_type: &str, what: PartKind) -> Typical {
    let part = TypicalPart { key: "main".into(), what, when: None, texts: BTreeMap::new(), article: String::new(), channel: None, signal: String::new() };
    Typical {
        meta: Meta::new(id),
        name: id.into(),
        aliases: vec![],
        description: String::new(),
        binds: vec![Bind { aggregate_type: aggregate_type.into(), variant: String::new() }],
        options: vec![],
        parts: vec![part],
        pipes: vec![],
        notes: vec![],
        note: String::new(),
    }
}

#[test]
fn the_sheets_of_the_sample_project_follow_the_standard_order() {
    let _s = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("sheet-plan");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let catalog = p.firma().join("Katalog");
    write_catalog(&catalog);
    let who = Author("Test".into());
    let mut c = Catalog::open(&catalog);
    c.save_typical(typical("pump", "aggr.pu", PartKind::Kit { name: "Motorabgang 3~".into() }), None, &who, "").unwrap();
    c.save_typical(typical("sensor", "aggr.tf", PartKind::Feeder { device: "Fühler".into() }), None, &who, "").unwrap();

    let mut w = crate::projekt::kxs_of(p.path());
    // made in reverse order: the plan must not follow the order the model holds them in
    w.doc.engineering_plant_make(&new_plant("H12", "wired")).unwrap();
    w.doc.engineering_plant_make(&new_plant("H2", "wired")).unwrap();

    let plan = w.doc.engineering_sheet_plan().unwrap();
    assert_eq!(plan, w.doc.engineering_sheet_plan().unwrap(), "the same on every run");
    assert!(plan.unplaced.is_empty(), "{:?}", plan.unplaced);

    let taken = w.doc.page_nums();
    let numbers: Vec<i64> = plan.sheets.iter().map(|s| s.number).collect();
    assert!(numbers.iter().all(|n| !taken.contains(n)), "{numbers:?} against {taken:?}");
    let mut sorted = numbers.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), numbers.len(), "every number once");

    // H2 before H12, and the sheets of each plant in rising numbers
    let plants: Vec<&str> = plan.sheets.iter().filter(|s| !s.plant.is_empty()).map(|s| s.plant.as_str()).fold(Vec::new(), |mut v, p| {
        if v.last() != Some(&p) {
            v.push(p);
        }
        v
    });
    assert_eq!(plants, ["H2", "H12"]);
    assert_eq!(numbers, sorted, "the plan lists the sheets in number order");

    // parts of one sheet never overlap
    for sheet in &plan.sheets {
        let mut slots: Vec<_> = sheet.slots.iter().collect();
        slots.sort_by(|a, b| a.x.total_cmp(&b.x));
        for pair in slots.windows(2) {
            assert!(pair[0].x + pair[0].width <= pair[1].x, "{}: {pair:?}", sheet.number);
        }
    }
    assert!(plan.sheets.iter().map(|s| s.slots.len()).sum::<usize>() >= 4, "the pumps and sensors of both plants are placed");
}

/// The sample project with a catalog whose pump typical is a kit and a field feeder, and the plant H30 made from it.
fn generated_sample(tag: &str) -> (kxtest::Projekt, kxcore::Workspace, kxcore::projdata::CompanyDirHere) {
    pump_sample(tag, false)
}

fn pump_sample(tag: &str, rated: bool) -> (kxtest::Projekt, kxcore::Workspace, kxcore::projdata::CompanyDirHere) {
    pump_copy(tag, rated, false)
}
pub(super) fn pump_copy(tag: &str, rated: bool, linked: bool) -> (kxtest::Projekt, kxcore::Workspace, kxcore::projdata::CompanyDirHere) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let catalog = p.firma().join("Katalog");
    if rated {
        super::engineering_plants::write_pump_catalog(&catalog, true);
    } else {
        write_catalog(&catalog);
    }
    let who = Author("Test".into());
    let mut t = typical("pump", "aggr.pu", PartKind::Kit { name: "Motorabgang 3~".into() });
    let feeder = TypicalPart {
        key: "field".into(),
        what: PartKind::Feeder { device: "Drehstrom-Motor".into() },
        when: None,
        texts: BTreeMap::new(),
        article: String::new(),
        channel: None,
        signal: String::new(),
    };
    t.parts.push(feeder);
    Catalog::open(&catalog).save_typical(t, None, &who, "").unwrap();
    let mut w = if linked { kxcore::Workspace::open(p.path()) } else { crate::projekt::kxs_of(p.path()) };
    w.doc.engineering_plant_make(&new_plant("H30", "wired")).unwrap();
    (p, w, firm)
}

#[test]
fn delivery_ventilation_preserves_the_terminal_and_reports_a_changed_typical() {
    use kxmodel::{
        edit::{Edit, Wires},
        Class,
    };
    use kxsdk::api::plant::regenerate::Do;
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, sample, _plc) = crate::sps::delivery_station();
    let _firm = kxcore::projdata::CompanyDirHere::enter(sample.firma());
    write_catalog(&sample.firma().join("Katalog"));
    assert!(w.project_create().ok);
    let station = kxcore::plc::overview(&w).stations.into_iter().find(|s| s.id == 1).unwrap();
    w.engineering_takeover().unwrap();
    w.rev_start().unwrap();
    w.doc.rev_new("L30", None, None).unwrap();
    let mut catalog = Catalog::open(&sample.firma().join("Katalog"));
    let who = Author("Test".into());
    let device = w.doc.field_devices().into_iter().find(|d| d.name.contains("PT100")).unwrap().name;
    catalog
        .save_product(
            kxcatalog::Product { meta: Meta::new("prod.tf"), maker: "Test".into(), typ: "PT100".into(), aggregate_type: "aggr.tf".into(), article_no: "TF-100".into(), ..Default::default() },
            None,
            &who,
            "",
        )
        .unwrap();
    let mut sensor = typical("sensor", "aggr.tf", PartKind::Feeder { device });
    let mut view = sensor.parts[0].clone();
    view.key = "principle".into();
    view.what = PartKind::Symbol { symbol: "FHP039".into(), at: [0., 0.], aggregate_code: "TF".into(), aggregate_name: String::new(), side: String::new() };
    sensor.parts.push(view);
    let version = catalog.save_typical(sensor.clone(), None, &who, "").unwrap();
    let plant = w.doc.engineering_rows_add("plant", vec![vec![("code".into(), "L30".into()), ("name".into(), "Lüftung Halle".into()), ("station".into(), station.tag.clone())]]).unwrap().0[0];
    let add = |w: &mut kxcore::Workspace, number: &str, name: &str| {
        let cells = [("plant", "L30"), ("code", "TF"), ("number", number), ("name", name), ("aggregate_type", "aggr.tf"), ("article", "TF-100")];
        let id = w.doc.engineering_rows_add("aggregate", vec![cells.into_iter().map(|(k, v)| (k.into(), v.into())).collect()]).unwrap().0[0];
        w.doc.engineering_plant_derive(plant).unwrap();
        id
    };
    let supply = add(&mut w, "001", "Zuluft");
    let first = w.engineering_generate("L30").unwrap();
    let original = first.drawn.iter().find(|d| d.origin.aggregate == supply && d.origin.part == "main").expect("supply sensor");
    let model = w.doc.model(original.sheet).unwrap();
    let terminal = model.devices.iter().find(|d| d.class == Class::Terminal && original.elements.contains(&d.id)).unwrap();
    let (id, ids, at) = (terminal.id, terminal.members.clone(), terminal.at);
    crate::projekt::apply_edit(&mut w, original.sheet, |sheet| Edit::Move { sheet, ids, by: [0., 10.], wires: Wires::Follow });
    let position = |w: &kxcore::Workspace| w.doc.model(original.sheet).unwrap().devices.iter().find(|d| d.id == id).unwrap().at;
    let moved = position(&w);
    assert_ne!(at, moved);
    let exhaust = add(&mut w, "002", "Abluft");
    let revised = w.engineering_regenerate("L30").unwrap();
    assert_eq!(revised.drawn.len(), 2, "{revised:?}");
    assert_eq!((first.assigned, revised.assigned), (1, 1), "{:?} {:?}", first.unassigned, revised.unassigned);
    let added = revised.drawn.iter().find(|d| d.origin.part == "main").unwrap();
    let principle = revised.drawn.iter().find(|d| d.origin.part == "principle").unwrap();
    assert_eq!(principle.origin.aggregate, exhaust);
    assert_ne!(principle.sheet, added.sheet);
    assert!(revised.skipped.is_empty(), "{:?}", revised.skipped);
    assert_eq!(added.origin.aggregate, exhaust);
    let sheet = w.doc.model(added.sheet).unwrap();
    for class in [Class::Terminal, Class::Cable] {
        assert!(sheet.devices.iter().any(|d| d.class == class && added.elements.contains(&d.id)), "{class:?}");
    }
    assert_eq!(position(&w), moved);
    let mark = w.doc.step_mark();
    let repeated = w.engineering_regenerate("L30").unwrap();
    assert_eq!(w.doc.step_mark(), mark, "repeating generation must not add an undo step");
    assert!(repeated.drawn.is_empty() && repeated.sheets.is_empty() && repeated.assigned == 0, "{repeated:?}");
    assert!(repeated.actions.iter().any(|a| a.what == Do::KeepHandChange), "{repeated:?}");
    use kxmodel::{
        norm::RuleId,
        pipeline::{Pipeline, Step, Target, Trigger},
    };
    let mut check = Pipeline::new("L30", vec![Step::new(Target::Rule(RuleId::DevTagTwice))]);
    check.triggers = vec![Trigger::Release];
    let dir = w.doc.pipeline_dir().unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(kxcore::pipeline::FILE), serde_json::to_vec(&check).unwrap()).unwrap();
    w.release_revision(None, true).unwrap();
    w.doc.rev_new("L30-B", None, None).unwrap();
    let row = |w: &kxcore::Workspace| w.doc.engineering_plant_states().into_iter().find(|r| r.code == "L30").unwrap();
    assert_eq!(w.doc.engineering_release_blocker(&row(&w)), None);
    let forced = kxcore::exec_arg(&mut w, "plc.assign", Some("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp=L30.TF001.X01;klasse=DI;verschieben=ja;trotzdem=ja"));
    assert!(forced.ok, "{}", forced.message);
    let reason = w.doc.engineering_release("L30").unwrap_err();
    assert!(reason.contains("L30.TF001.X01") && reason.contains("AI"), "{reason}");
    assert!(w.undo());
    w.doc.engineering_release("L30").unwrap();
    w.doc.engineering_rows_add("plant", vec![vec![("code".into(), "L31".into())]]).unwrap();
    assert_eq!(row(&w).state, kxcore::insert::PlantState::Released);
    // An unrelated invalid bus blocks both a new approval and an existing one.
    w.doc.engineering_rows_add("bus_segment", vec![vec![("name".into(), "Review bus".into()), ("kind".into(), "Modbus RTU".into())]]).unwrap();
    w.doc.engineering_rows_add("bus_device", vec![vec![("name".into(), "Review device".into()), ("segment".into(), "Review bus".into())]]).unwrap();
    assert!(!w.doc.engineering_bus_check().unwrap().is_empty());
    assert_eq!(row(&w).state, kxcore::insert::PlantState::Generated);
    assert!(w.doc.engineering_release("L30").unwrap_err().contains("Projektbus"));
    assert!(w.undo());
    assert!(w.undo());
    assert_eq!(row(&w).state, kxcore::insert::PlantState::Released);
    let station_id = w.doc.project.as_ref().unwrap().project.objects().stations.iter().find(|(_, s)| s.tag == station.tag).unwrap().0;
    w.doc.engineering_cells_set(vec![kxcore::engineering_tables::CellIn { object: station_id.into(), key: "name".into(), text: "L30 neu".into() }]).unwrap();
    assert_eq!(row(&w).state, kxcore::insert::PlantState::Generated);
    sensor.parts[0].article = "PT100-B".into();
    catalog.save_typical(sensor, Some(version), &who, "").unwrap();
    let conflict = w.engineering_regenerate("L30").unwrap();
    assert!(conflict.actions.iter().any(|a| a.what == Do::Conflict && a.aggregate == supply), "{conflict:?}");
    let review = w.doc.generation_review(plant, "L30", Some(&conflict));
    assert!(review.iter().any(|i| i.kind == "conflict" && i.object == supply && i.sheet == Some(original.sheet) && i.part == "main" && i.needs_review), "{review:?}");
    assert_eq!(position(&w), moved);
}

#[test]
fn a_plant_is_drawn_on_new_sheets_in_one_undo_step_and_the_same_way_twice() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm) = generated_sample("generate-a");
    let before = w.doc.page_nums();
    let script = w.doc.engineering_script("H30").unwrap();
    w.doc.kloxy.as_mut().unwrap().trace_sheet_reads();
    let counts = w.doc.resource_counts();
    let got = w.engineering_generate("H30").unwrap();
    let trace = w.doc.kloxy.as_mut().unwrap().take_sheet_reads();
    use kxkxp::store::SheetRead::{Batch, Graph};
    for part in &got.drawn {
        let id = w.doc.sheet_id(part.sheet).unwrap();
        let start = trace.iter().position(|event| *event == Batch(id)).expect("placement batch");
        assert_eq!(trace[start..].iter().filter(|e| **e == Graph(id)).count(), 1, "{trace:?}");
    }
    let next = w.doc.resource_counts();
    assert_eq!(next.placements - counts.placements, got.drawn.len() as u64);
    assert_eq!(next.tagging - counts.tagging, 1);

    let made: Vec<i64> = script.steps.iter().filter_map(|s| if let kxsdk::api::plant::generate::Step::Sheet { number, .. } = s { Some(*number) } else { None }).collect();
    assert_eq!(got.sheets, made);
    assert!(made.iter().all(|n| !before.contains(n)) && made.iter().all(|n| w.doc.page_nums().contains(n)));
    assert!(got.skipped.is_empty(), "{:?}", got.skipped);
    assert_eq!(got.drawn.len(), 2, "the pump: its kit and its field feeder");
    assert!(got.drawn.iter().all(|d| d.origin.typical == "pump" && !d.elements.is_empty() && made.contains(&d.sheet)));
    {
        use kxmodel::edit::Book;
        use kxsdk::api::plant::assembly::FieldPath;
        let feeder = got.drawn.iter().find(|p| p.origin.part == "field").unwrap();
        let m = w.doc.model(feeder.sheet).unwrap();
        let devices = Book::devices(w.doc.kloxy.as_ref().unwrap());
        let owned = |d: &kxmodel::Placement| feeder.elements.contains(&d.id);
        let placed = |id| m.devices.iter().find(|d| d.placement == Some(id)).unwrap();
        let cores = w.doc.cable_cores(&w.doc.core_overrides());
        let mut checked = 0;
        for (id, path) in kxmodel::termplan::terminal_links(&m) {
            let term = placed(id);
            if !owned(term) {
                continue;
            }
            let field = path.outer.expect("field pin");
            let cable = path.cable.expect("single core");
            let core = placed(cable.placement).pins[cable.index].name.clone();
            assert!(cores.iter().any(|row| row.page == feeder.sheet && row.sym == cable.placement && row.core == core), "core {core} missing from list");
            let pin = placed(field.placement).pins[field.index].id;
            let mut expected = FieldPath { core, terminal: Some(term.pins[0].name.clone()), shielded: None, reserves: Default::default() };
            assert_eq!(expected.terminal(&m, &devices, pin, owned).unwrap(), term.pins[0].id);
            expected.reserves.insert(expected.core.clone());
            assert!(expected.terminal(&m, &devices, pin, owned).is_err());
            checked += 1;
        }
        assert!(checked >= 3);
    }
    // the origin is kept with the project, and goes with undo
    let kept = |w: &kxcore::Workspace| w.doc.kloxy.as_ref().and_then(|k| k.generated().cloned()).map(|g| g.parts.len()).unwrap_or(0);
    assert_eq!(kept(&w), 2);

    // the kit hangs on the power sheet, the feeder on the field sheet
    let tags = |w: &kxcore::Workspace| -> Vec<(i64, Vec<String>)> { made.iter().map(|n| (*n, w.doc.model(*n).unwrap().devices.iter().map(|d| d.tag()).collect())).collect() };
    let first = tags(&w);
    assert!(first.iter().any(|(_, t)| !t.is_empty()), "{first:?}");

    // one undo step takes the sheets and everything on them back
    assert!(w.undo());
    assert_eq!(w.doc.page_nums(), before);
    assert_eq!(kept(&w), 0, "the origin goes back with the step");

    // the same model gives the same drawing
    let (_p2, mut w2, _firm2) = generated_sample("generate-b");
    let again = w2.engineering_generate("H30").unwrap();
    assert_eq!(got.drawn.len(), again.drawn.len());
    for (a, b) in got.drawn.iter().zip(&again.drawn) {
        assert_eq!((a.sheet, &a.elements), (b.sheet, &b.elements));
    }
    assert_eq!(tags(&w2), first);
}

#[test]
fn regenerating_keeps_hand_changes_draws_what_is_new_and_stays_calm_otherwise() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm) = generated_sample("regenerate");
    let first = w.engineering_generate("H30").unwrap();
    assert!(w.engineering_generate("H30").unwrap_err().contains("schon erzeugt"), "a second plain generation would draw everything twice");
    let numbers_before = w.doc.page_nums();
    let tags = |w: &kxcore::Workspace, sheets: &[i64]| -> Vec<(i64, Vec<String>)> { sheets.iter().map(|n| (*n, w.doc.model(*n).unwrap().devices.iter().map(|d| d.tag()).collect())).collect() };
    let state = tags(&w, &first.sheets);

    // nothing changed: regenerating does nothing
    let calm = w.engineering_regenerate("H30").unwrap();
    assert!(calm.drawn.is_empty() && calm.sheets.is_empty(), "{calm:?}");
    assert!(calm.actions.iter().all(|a| a.what == kxsdk::api::plant::regenerate::Do::Keep), "{:?}", calm.actions);
    assert_eq!(w.doc.page_nums(), numbers_before);
    assert_eq!(tags(&w, &first.sheets), state);

    let before = w.generation_preview(Some("H30")).unwrap();
    let token = before["token"].as_str().unwrap();
    assert!(before["changes"].as_array().unwrap().is_empty());
    w.check_generation_preview(Some("H30"), token).unwrap();
    assert!(w.check_generation_preview(None, token).is_err());
    // the planner deletes the field feeder by hand: it stays deleted
    let feeder = first.drawn.iter().find(|d| d.origin.part == "field").unwrap();
    crate::projekt::apply_edit(&mut w, feeder.sheet, |sheet| kxmodel::edit::Edit::Delete { sheet, ids: feeder.elements.clone() });
    assert!(w.check_generation_preview(Some("H30"), token).is_err());
    let preview = w.generation_preview(Some("H30")).unwrap();
    assert_eq!(preview["changes"][0]["action"]["what"], "stays_deleted");
    let again = w.engineering_regenerate("H30").unwrap();
    assert!(again.drawn.is_empty(), "{again:?}");
    assert!(again.actions.iter().any(|a| a.part == "field" && a.what == kxsdk::api::plant::regenerate::Do::StaysDeleted), "{:?}", again.actions);
    assert!(w.doc.model(feeder.sheet).unwrap().devices.iter().all(|d| !feeder.elements.contains(&d.id)), "still gone");
}

#[test]
fn generation_release_scope_tracks_shared_bus_peers_without_importing_their_whole_plant() {
    use kxproject::ObjectId;
    let _s = kxcore::settings::SettingsHere::enter();
    let (_sample, mut w, _file, _firm) = super::engineering_plants::open("release-scope");
    w.doc.engineering_plant_make(&new_plant("H30", "wired")).unwrap();
    let mut add = |kind: &str, cells: &[(&str, &str)]| w.doc.engineering_rows_add(kind, vec![cells.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()]).unwrap().0[0];
    let other = add("plant", &[("code", "H31")]);
    let segment = add("bus_segment", &[("name", "Lüftung"), ("kind", "Modbus RTU")]);
    let own = add("bus_device", &[("name", "Pumpe"), ("segment", "Lüftung"), ("aggregate", "H30.PU001")]);
    let peer = add("bus_device", &[("name", "Gateway"), ("segment", "Lüftung")]);
    let outside = add("bus_device", &[("name", "Reserve")]);
    let plant = w.doc.engineering_plant_states().into_iter().find(|r| r.code == "H30").unwrap().plant;
    let ObjectId::Plant(id) = plant else { panic!() };
    let project = &w.doc.project.as_ref().unwrap().project;
    let inputs = project.plant_release_inputs(id);
    for key in [plant, segment, own, peer] {
        assert!(inputs.contains_key(&key), "{key:?}");
    }
    for key in [other, outside] {
        assert!(!inputs.contains_key(&key), "{key:?}");
    }
}

#[test]
fn the_whole_project_is_drawn_in_one_command_and_a_second_run_changes_nothing() {
    use kxcore::insert::PlantState;
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm) = generated_sample("project-run");
    let rows = w.doc.engineering_plant_states();
    let h30 = rows.iter().find(|r| r.code == "H30").expect("the sample plant is listed");
    assert_eq!((h30.state, h30.parts), (PlantState::Complete, 0), "{:?}", w.doc.engineering_missing(h30.plant));

    let run = w.engineering_generate_project().unwrap();
    let got = run.plants.iter().find(|p| p.code == "H30").unwrap();
    assert_eq!(got.state, PlantState::Generated);
    assert!(got.left.is_none(), "{got:?}");
    assert_eq!(got.done.as_ref().unwrap().drawn.len(), 2);
    let unplaced = got.review.iter().find(|i| i.kind == "unplaced").expect("the test catalog has no sensor typical");
    assert!(unplaced.needs_review && unplaced.message.contains("TF001"));
    let target = kxtest::Temp::new("generation-review");
    let folder = w.doc.engineering_run_bundle(target.path(), Some(&run)).unwrap();
    let exported: serde_json::Value = serde_json::from_slice(&std::fs::read(folder.join("Generierung.json")).unwrap()).unwrap();
    assert_eq!(exported, serde_json::to_value(&run).unwrap());
    let comparison = std::fs::read_to_string(folder.join("Vergleich.txt")).unwrap();
    assert!(comparison.contains("generierte Blätter") && comparison.contains("H30"));
    assert!(w.doc.engineering_plant_states().iter().find(|r| r.code == "H30").is_some_and(|r| r.state == PlantState::Generated && r.parts == 2));

    // the second run compares and draws nothing
    let differences = w.doc.engineering_comparison().unwrap();
    assert!(differences.iter().any(|s| s.contains("H30")), "{differences:?}");
    let pages = w.doc.page_nums();
    let again = w.engineering_generate_project().unwrap();
    let calm = again.plants.iter().find(|p| p.code == "H30").unwrap().done.as_ref().unwrap();
    assert!(calm.drawn.is_empty() && calm.sheets.is_empty(), "{calm:?}");
    assert_eq!(w.doc.page_nums(), pages);
}

#[test]
fn engineering_generation_through_the_agent_can_be_discarded() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm) = generated_sample("generate-agent");
    let before = w.doc.page_nums();
    let t = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = 102;
    let call = |w: &mut kxcore::Workspace, preview: bool| w.ai_tool(t, "engineering_generate", &serde_json::json!({"codes":["H30"],"preview":preview})).unwrap().0;
    let preview = call(&mut w, true);
    assert!(!preview["items"][0]["script"]["steps"].as_array().unwrap().is_empty());
    assert!(preview["items"][0]["review"].as_array().unwrap().iter().any(|i| i["kind"] == "unplaced" && i["object"].is_string()));
    assert_eq!(w.doc.page_nums(), before);
    assert!(!call(&mut w, false)["items"][0]["result"]["sheets"].as_array().unwrap().is_empty());
    let pages = w.doc.page_nums();
    let expected = serde_json::json!({"page":102,"tag":"-MISSING","source":"Prüffall","symbol":"Motor"});
    let second = w.ai_tool(t, "engineering_generate", &serde_json::json!({"codes":["H30"],"expected":[expected]})).unwrap().0;
    assert!(second["items"][0]["result"]["drawn"].as_array().unwrap().is_empty());
    assert_eq!(pages, w.doc.page_nums());
    let findings = w.gate_state().unwrap_err();
    assert!(findings.iter().any(|s| s.contains("-MISSING")), "{findings:?}");
    assert!(!findings.iter().any(|s| s.contains("Neu abgleichen")), "{findings:?}");
    assert!(w.accept_proposal().is_err());
    assert!(w.discard_proposal().is_some());
    assert_eq!(w.doc.page_nums(), before);
    assert_eq!(w.doc.engineering_plant_states().iter().find(|r| r.code == "H30").unwrap().parts, 0);
}

#[test]
fn engineering_takeover_keeps_known_aggregates_and_does_not_duplicate_stations() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm) = generated_sample("takeover-repeat");
    let first = w.engineering_takeover().unwrap();
    let before = w.doc.engineering_table("station").unwrap().rows.len();
    let again = w.engineering_takeover().unwrap();
    assert_eq!(first.stations, again.stations);
    assert_eq!(before, w.doc.engineering_table("station").unwrap().rows.len());
    assert_eq!(first.plants, again.plants);
    assert!(first.plants > 0);
    assert_eq!(again.wired, 0, "taking over the same inputs must not duplicate points");
    assert_eq!(first.channels, again.channels);
    assert!(w.doc.engineering_plant_states().iter().any(|p| p.code == "H30"));
}

#[test]
fn engineering_rating_changes_preserve_manual_positions() {
    use kxcore::engineering_tables::CellIn;
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm) = pump_sample("engineering-rated", true);
    let run = w.engineering_generate("H30").unwrap();
    let kit = run.drawn.iter().find(|p| p.origin.part != "field").unwrap();
    let m = w.doc.model(kit.sheet).unwrap();
    let dev = m.devices.iter().find(|d| d.article == "F1").expect("rated protection").id;
    let device = m.devices.iter().find(|d| d.id == dev).unwrap();
    let pos = device.at;
    let ids = device.members.clone();
    crate::projekt::apply_edit(&mut w, kit.sheet, |sheet| kxmodel::edit::Edit::Move { sheet, ids, by: [0., 10.], wires: kxmodel::edit::Wires::Follow });
    let moved = w.doc.model(kit.sheet).unwrap().devices.iter().find(|d| d.id == dev).unwrap().at;
    assert_ne!(pos, moved);
    w.doc.engineering_cells_set(vec![CellIn { object: kit.origin.aggregate, key: "params".into(), text: "power_kw=2".into() }]).unwrap();
    let changed = w.engineering_regenerate("H30").unwrap();
    let after = w.doc.model(kit.sheet).unwrap();
    assert_eq!(after.devices.iter().find(|d| d.id == dev).unwrap().at, moved);
    assert!(after.devices.iter().any(|d| d.id == dev && d.article == "F2"), "{changed:?}");
    let repeated = w.engineering_regenerate("H30").unwrap();
    assert!(repeated.drawn.is_empty() && repeated.sheets.is_empty(), "{repeated:?}");
    assert_eq!(w.doc.model(kit.sheet).unwrap().devices.iter().find(|d| d.id == dev).unwrap().at, moved);
}

#[test]
fn engineering_agent_requires_segment_and_address_for_bus_plants_only() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm) = generated_sample("agent-bus-gate");
    w.doc.engineering_plant_make(&new_plant("H31", "bus")).unwrap();
    let sid = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = 102;
    for code in ["H30", "H31"] {
        w.ai_tool(sid, "engineering_generate", &serde_json::json!({"codes":[code]})).unwrap();
        let findings = w.gate_state().err().unwrap_or_default();
        for key in ["Bussegment", "Busadresse"] {
            assert_eq!(findings.iter().any(|f| f.contains(key)), code == "H31", "{findings:?}");
        }
        w.discard_proposal().unwrap();
    }
}

#[test]
fn company_roles_generate_without_a_whole_pump_typical() {
    let _s = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("compose-pump");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let dir = p.firma().join("Katalog");
    write_catalog(&dir);
    let mut cat = Catalog::open(&dir);
    for (id, what) in [("power", PartKind::Kit { name: "Motorabgang 3~".into() }), ("motor", PartKind::Feeder { device: "Drehstrom-Motor".into() })] {
        let mut part = typical(id, "aggr.pu", what);
        part.binds.clear();
        cat.save_typical(part, None, &Author("Test".into()), "").unwrap();
    }
    let folder = p.firma().join("Typicals");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("pu.composition.json");
    let mut recipe = serde_json::json!({"id":"assembled","aggregate_type":"aggr.pu","connection":"wired","roles":[
        {"key":"main","kit":"Motorabgang 3~","alternatives":["motor","power"]},
        {"key":"field","device":"Drehstrom-Motor","alternatives":["absent"]}
    ]});
    std::fs::write(&path, recipe.to_string()).unwrap();
    let mut w = crate::projekt::kxs_of(p.path());
    w.doc.engineering_plant_make(&new_plant("H30", "wired")).unwrap();
    assert!(w.doc.engineering_script("H30").unwrap_err().contains("field"));
    recipe["roles"][1]["alternatives"] = serde_json::json!(["motor"]);
    std::fs::write(&path, recipe.to_string()).unwrap();
    let got = w.engineering_generate("H30").unwrap();
    assert_eq!(got.drawn.len(), 2);
    assert!(got.drawn.iter().all(|d| d.origin.typical == "assembled"));
    let folder = dir.join("Verbindungen");
    std::fs::create_dir_all(&folder).unwrap();
    let port = serde_json::json!({"plant":"H30","equipment":"PU001","role":"pump","variant":"wired","example":"R","part":"field","point":"R01"});
    let link = serde_json::json!([{"id":"pair","reviewed_by":"Test","version":1,"ends":[port,port]}]);
    std::fs::write(folder.join("return.circuit.json"), link.to_string()).unwrap();
    let plan = w.doc.engineering_script("H30").unwrap();
    assert!(plan.composition.connections.is_empty());
    assert!(plan.gaps.iter().any(|g| g.field == "connection" && g.part == "pair"));
    assert!(plan.steps.iter().any(|s| matches!(s, kxsdk::api::plant::generate::Step::Part { .. })));

    let again = w.engineering_regenerate("H30").unwrap();
    assert!(again.drawn.is_empty() && again.sheets.is_empty());
}

#[test]
fn planning_trace_preview_and_frozen_generation_survive_reopen() {
    use serde_json::{json, Value};
    let _settings = kxcore::settings::SettingsHere::enter();
    for linked in [false, true] {
        let (_p, mut w, _firm) = pump_copy(if linked { "planned-ewf" } else { "planned-kxs" }, false, linked);
        assert_eq!(w.doc.twin.is_some(), linked);
        let path = w.doc.project_path().unwrap().clone();
        let owner = w.doc.engineering_plant_states().into_iter().find(|r| r.code == "H30").unwrap().plant;
        let source = json!({"document":"Heizung","version":"1","location":"2","author":"Test"});
        let read = |w: &mut kxcore::Workspace| w.planning(json!({"revision":"","actions":[]}), None).unwrap()["snapshot"]["revision"].clone();
        let add = json!({"revision":read(&mut w),"actions":[{"op":"add","kind":"plant","name":"H30","id":"H","source":source},{"op":"bind","id":"H","object":owner}]});
        let bind = w.planning(add.clone(), None).unwrap();
        assert!(!bind["traces"].as_object().unwrap().is_empty());
        let aggregate = kxproject::ObjectId::from_code(bind["traces"].as_object().unwrap().keys().next().unwrap()).unwrap();
        assert!(!bind["io"].as_object().unwrap().is_empty());
        assert_eq!(bind["traces"], w.planning(add.clone(), None).unwrap()["traces"]);
        let token = |v: &Value| Some(v["token"].as_str().unwrap().to_owned());
        w.planning(add, token(&bind)).unwrap();
        let task = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == task).unwrap().ctx_page = 102;
        let preview = |w: &mut kxcore::Workspace| w.ai_tool(task, "engineering_generate", &json!({"codes":["H30"],"preview":true})).unwrap().0["items"][0].clone();
        assert!(preview(&mut w)["skipped"].is_string());
        let context = w.equipment_context(aggregate, None).unwrap();
        assert!(context["planning"]["blocked"].is_string());
        assert_eq!(context["planning"]["questions"][0]["key"], "medium");
        let confirm = json!({"revision":read(&mut w),"actions":[{"op":"set","id":"H","key":"medium","status":"confirmed","reason":"geprüft","evidence":{"value":"Water","source":source}}]});
        let pages = w.doc.page_nums();
        let unrelated = w.doc.sheet_revision(102).unwrap();
        let view = w.planning(confirm.clone(), None).unwrap();
        assert_eq!(pages, w.doc.page_nums());
        w.planning(confirm.clone(), token(&view)).unwrap();
        assert!(w.planning(confirm.clone(), token(&view)).is_err());
        assert!(w.undo());
        assert_eq!(read(&mut w), confirm["revision"]);
        assert!(w.redo());
        assert_eq!(w.doc.sheet_revision(102), Some(unrelated));
        let frozen = preview(&mut w);
        assert_eq!(frozen["planning"]["facts"]["H"]["origin"], source);
        let rev = &frozen["planning_revision"];
        assert!(rev.is_string());
        assert!(w.ai_tool(task, "engineering_generate", &json!({"codes":["H30"],"planning":{"H30":"stale"}})).is_err());
        assert!(!w.proposal_open());
        let apply = json!({"codes":["H30"],"planning":{"H30":rev}});
        let result = w.ai_tool(task, "engineering_generate", &apply).unwrap().0;
        assert_eq!(result["items"][0]["planning_revision"], *rev);
        assert!(!result["items"][0]["pending_checks"].as_array().unwrap().is_empty());
        // New evidence inside the open proposal must invalidate the drawing it accompanies.
        let mut conflict = json!({"revision":read(&mut w),"rows":[{"id":"H","key":"medium","value":"Glycol","input":"brief","document":"Update","version":"2","location":"3","author":"Test"}]});
        let update = w.ai_tool(task, "engineering_planning", &conflict).unwrap().0;
        conflict["token"] = update["token"].clone();
        w.ai_tool(task, "engineering_planning", &conflict).unwrap();
        let findings = w.gate_state().unwrap_err();
        assert!(findings.iter().any(|s| s.contains("Planungsgrundlage")), "{findings:?}");
        assert!(w.accept_proposal().is_err());
        assert!(w.accept_proposal_with(true).is_err());
        assert!(w.discard_proposal().is_some());
        assert_eq!(w.doc.page_nums(), pages);
        let made = w.engineering_generate("H30").unwrap();
        assert!(!made.drawn.is_empty());
        w.save().unwrap();
        let change = |w: &mut kxcore::Workspace| {
            let mut modified = confirm.clone();
            modified["revision"] = read(w);
            modified["actions"][0]["evidence"]["source"]["version"] = json!("2");
            modified["actions"][0]["evidence"]["value"] = json!("Glycol");
            w.planning(modified, None).unwrap()
        };
        let warm = change(&mut w);
        for part in &made.drawn {
            assert!(warm["sheets"][part.sheet.to_string()].as_array().unwrap().contains(&json!(part.origin.aggregate.code())));
        }
        drop(w);
        let mut w = kxcore::Workspace::open(&path);
        assert_eq!(w.doc.twin.is_some(), linked);
        let context = w.equipment_context(aggregate, None).unwrap();
        assert_eq!(context["planning"]["revision"], *rev);
        assert_eq!(context["planning"]["facts"]["H"]["fields"]["medium"]["selected"]["source"], source);
        let cold = change(&mut w);
        for key in ["sheets", "traces", "io", "lists", "impact"] {
            assert_eq!(warm[key], cold[key], "{key}");
        }
        let repeat = w.engineering_regenerate("H30").unwrap();
        assert!(repeat.drawn.is_empty() && repeat.sheets.is_empty());
    }
}

pub(super) fn school_change(w: &mut kxcore::Workspace, expected: &serde_json::Value) {
    use serde_json::{json, Value};
    let source = json!({"document":"Raumliste","author":"Planung","version":"1","location":"1"});
    let apply = |w: &mut kxcore::Workspace, actions: Vec<Value>| {
        let read = w.planning(json!({"revision":"","actions":[]}), None).unwrap();
        let request = json!({"revision":read["snapshot"]["revision"],"actions":actions});
        let preview = w.planning(request.clone(), None).unwrap();
        w.planning(request, Some(preview["token"].as_str().unwrap().to_owned())).unwrap();
        preview
    };
    let cooling = |value: bool| json!({"op":"set","id":"K","key":"cooling","status":"confirmed","reason":"geprüft","evidence":{"value":value,"source":source}});
    let mut rows = vec![json!({"op":"add","kind":"room_type","name":"Klassenzimmer","id":"K","quantity":24,"source":source}), cooling(true)];
    for n in 0..24 {
        let id = format!("R{n}");
        rows.push(json!({"op":"add","id":id,"name":id,"kind":"room","parent":"K","source":source}));
    }
    rows.push(json!({"op":"set","id":"R0","key":"cooling","status":"excluded","reason":"Keine Kühlung","evidence":{"value":null,"source":source}}));
    apply(w, rows);
    let change = apply(w, vec![cooling(false)]);
    let rooms = change["impact"]["affected"].as_array().unwrap().iter().filter(|x| x.as_str().unwrap().starts_with('R')).count();
    assert_eq!(expected["rooms"], rooms);
    assert!(change["impact"]["preserved"].as_array().unwrap().contains(&json!("R0")));
}

#[test]
fn engineering_school_feedback_reopens_on_native_and_linked_copies() {
    feedback_replay("school");
}

#[test]
fn engineering_retrofit_feedback_reopens_on_native_and_linked_copies() {
    feedback_replay("retrofit");
}

fn feedback_replay(start: &str) {
    use serde_json::{json, Value};
    let _settings = kxcore::settings::SettingsHere::enter();
    let manifest: Value = serde_json::from_str(include_str!("../ki/checked-draft.json")).unwrap();
    assert_eq!(manifest["protocol"], 1);
    assert!(manifest["starts"].as_array().unwrap().contains(&json!(start)));
    for format in manifest["formats"].as_array().unwrap() {
        let linked = format == "linked";
        let (_p, mut w, _firm) = pump_copy(&format!("feedback-{start}-{linked}"), false, linked);
        if start == "school" {
            school_change(&mut w, &manifest["expected"]);
            let create = w.ai_new_task(1).unwrap();
            w.ai.sessions.iter_mut().find(|s| s.id == create).unwrap().ctx_page = 102;
            w.ai_tool(create, "engineering_plant_make", &json!({"plant_type":"plant.heating","code":"H01","options":{"pump":"bus"}})).unwrap();
            w.accept_proposal().unwrap();
        } else {
            w.doc.engineering_plant_make(&new_plant("H01", "bus")).unwrap();
        }
        w.doc.engineering_plant_make(&new_plant("H02", "bus")).unwrap();
        let path = w.doc.project_path().unwrap().clone();
        let source = manifest["scope"][0].as_str().unwrap();
        let brief = json!({"plants":["H01"],"clauses":[],"binding":{"source":source,"key":"H01.PU001.R01","address":"40087"}}).to_string();
        let approve = |w: &mut kxcore::Workspace| {
            let task = w.ai_new_task(1).unwrap();
            w.ai.sessions.iter_mut().find(|s| s.id == task).unwrap().ctx_page = 102;
            let view: Value = serde_json::from_str(&w.ai_draft_review(task, &brief, None).unwrap()).unwrap();
            w.ai_draft_review(task, &brief, Some(view["token"].as_str().unwrap().to_owned())).unwrap();
            task
        };
        let inspect = |w: &mut kxcore::Workspace, task| w.ai_tool(task, "engineering_review", &json!({})).unwrap().0;
        let correct = |w: &mut kxcore::Workspace, task, result: &Value| w.ai_tool(task, "engineering_repair", &json!({"reference":source,"revision":result["revision"]})).unwrap().0;
        let task = approve(&mut w);
        let untouched = w.doc.sheet_revision(102).unwrap();
        let matches = w.ai_tool(task, "engineering_comparable", &json!({"reference":source,"page":102,"role":"feedback"})).unwrap().0;
        let example = matches["items"].as_array().unwrap().iter().find(|r| r["key"] == "H02.PU001.R01").expect("feedback example");
        assert!(matches["items"].as_array().unwrap().iter().all(|r| r["key"] != "H02.PU001.S01"));
        let plan = w.ai_tool(task, "engineering_generate", &json!({"codes":["H01"],"preview":true,"example":{"reference":source,"source":example["source"]}})).unwrap().0;
        assert_eq!(plan["example"]["source"], example["source"]);
        assert!(!w.proposal_open());
        let first = inspect(&mut w, task);
        assert_eq!(first["findings"][0]["status"], "failed", "{first}");
        assert_eq!(correct(&mut w, task, &first)["changed"], true);
        assert_eq!(inspect(&mut w, task)["findings"][0]["status"], "verified");
        w.accept_proposal().unwrap();
        assert!(w.undo());
        assert_eq!(inspect(&mut w, task)["findings"][0]["status"], "failed");
        assert!(w.redo());
        assert_eq!(w.doc.sheet_revision(102), Some(untouched));
        w.save().unwrap();
        drop(w);
        let mut w = kxcore::Workspace::open(&path);
        assert_eq!(w.doc.twin.is_some(), linked);
        let task = approve(&mut w);
        let after = inspect(&mut w, task);
        assert_eq!(after["findings"][0]["status"], "verified", "{after}");
        let before = w.doc.project_revision();
        assert_eq!(correct(&mut w, task, &after)["changed"], false);
        assert_eq!(w.doc.project_revision(), before);
        assert!(!w.proposal_open());
    }
}

#[test]
fn repair_rated_article_only_with_reviewed_generation_evidence() {
    use serde_json::{json, Value};
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm) = pump_sample("review-rated", true);
    let original = w.doc.page_nums();
    let task = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == task).unwrap().ctx_page = 102;
    let generate = |w: &mut kxcore::Workspace| w.ai_tool(task, "engineering_generate", &json!({"codes":["H30"]})).unwrap();
    generate(&mut w);
    let (page, tag, symbol) = w
        .doc
        .page_nums()
        .into_iter()
        .filter(|n| !original.contains(n))
        .find_map(|n| {
            let m = w.doc.model(n)?;
            let d = m.devices.iter().find(|d| d.article == "F1")?;
            Some((n, d.tag(), d.symbol_name.clone()))
        })
        .unwrap();
    w.discard_proposal().unwrap();
    let brief=json!({"plants":["H30"],"clauses":[{"origin":"request","reference":"motor-protection","requirement":{"placement":{"page":page,"tag":tag,"symbol":symbol,"source":"motor-protection","article":"F1"}}}]}).to_string();
    let view: Value = serde_json::from_str(&w.ai_draft_review(task, &brief, None).unwrap()).unwrap();
    w.ai_draft_review(task, &brief, Some(view["token"].as_str().unwrap().into())).unwrap();
    generate(&mut w);
    let review = |w: &mut kxcore::Workspace| w.ai_tool(task, "engineering_review", &json!({})).unwrap().0;
    let baseline = review(&mut w);
    assert_eq!(baseline["findings"][0]["status"], "verified", "{baseline}");
    let clean = w.doc.model(page).unwrap();
    let device = clean.devices.iter().find(|d| d.tag() == tag).unwrap().placement.unwrap().as_i64();
    w.ai_tool(task, "set_list_cells", &json!({"field":"typ","syms":[device],"value":"F2"})).unwrap();
    let fault = review(&mut w);
    assert_eq!(fault["findings"][0]["status"], "failed", "{fault}");
    w.ai_tool(task, "engineering_repair", &json!({"reference":"motor-protection","revision":fault["revision"]})).unwrap();
    assert_eq!(review(&mut w)["findings"], baseline["findings"]);
    let repaired = w.doc.model(page).unwrap();
    assert_eq!(repaired.devices, clean.devices);
    assert_eq!(repaired.wires, clean.wires);
    let manual = clean.devices.iter().find(|d| d.tag() == tag).unwrap().id;
    crate::projekt::apply_edit(&mut w, page, |sheet| kxmodel::edit::Edit::SetArticle { sheet, device: manual, article: "F2".into() });
    let external = review(&mut w);
    let reason = w.ai_tool(task, "engineering_repair", &json!({"reference":"motor-protection","revision":external["revision"]})).unwrap_err();
    assert!(reason.contains("Quellen"), "{reason}");
    assert_eq!(w.doc.model(page).unwrap().devices.iter().find(|d| d.id == manual).unwrap().article, "F2");
    w.discard_proposal().unwrap();
    assert_eq!(w.doc.page_nums(), original);
}

#[test]
fn planner_draws_only_the_previewed_heating_group_without_script_or_auto_accept() {
    use kxagents::agents::Who;
    use serde_json::json;
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_copy, mut w, _firm) = pump_copy("conversation-heating", false, false);
    w.doc.engineering_plant_make(&new_plant("H01", "wired")).unwrap();
    let task = w.ai_new_task(1).unwrap();
    let s = w.ai.sessions.iter_mut().find(|s| s.id == task).unwrap();
    s.ctx_page = 102;
    s.push(Who::User, "Zeichne eine Heizung für H01. Prinzip und Elektro.", vec![]);
    let original = w.doc.page_nums();
    let generate = |w: &mut kxcore::Workspace, code: &str, preview: bool| w.ai_tool(task, "engineering_generate", &json!({"codes":[code],"preview":preview})).map(|a| a.0);
    assert!(generate(&mut w, "H30", true).is_err());
    assert!(generate(&mut w, "H01", false).is_err());
    let plan = generate(&mut w, "H01", true).unwrap();
    assert_eq!(plan["items"][0]["code"], "H01");
    assert!(plan["items"][0]["review"].is_array());
    assert_eq!(original, w.doc.page_nums());
    assert!(!w.proposal_open());
    let result = generate(&mut w, "H01", false).unwrap();
    assert_eq!(result["items"][0]["code"], "H01");
    assert!(w.proposal_open());
    assert!(w.doc.page_nums().len() > original.len());
    assert!(w.discard_proposal().is_some());
    assert_eq!(w.doc.page_nums(), original);
}
