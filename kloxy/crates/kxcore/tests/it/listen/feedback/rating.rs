//! A missing rating must hold generation. A reviewed change must preserve manual geometry.
use super::super::{engineering_plants::new_plant, engineering_sheets::pump_copy};
use kxcore::{engineering_tables::CellIn, Workspace};
use serde_json::{json, Value};

fn task(w: &mut Workspace) -> u64 {
    let task = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == task).unwrap().ctx_page = 102;
    task
}

fn missing(mut w: Workspace, client: &str, input_graph: Value) -> Value {
    let owner = w.doc.engineering_plant_states().into_iter().find(|r| r.code == "H30").unwrap().plant;
    let source = json!({"document":"Schedule","author":"Test","version":"1","location":"1"});
    let actions = json!([
        {"op":"add","id":"H30","kind":"plant","name":"Heizung","source":source},
        {"op":"bind","id":"H30","object":owner},
        {"op":"set","id":"H30","key":"medium","status":"confirmed","reason":"Test","evidence":{"value":"Water","source":source}},
        {"op":"add","id":"P","parent":"H30","kind":"pump","name":"Pumpe","source":source},
        {"op":"set","id":"P","key":"communication","status":"confirmed","reason":"Test","evidence":{"value":"wired","source":source}}
    ]);
    let read = |w: &mut Workspace| w.planning(json!({"revision":"","actions":[],"target":"electrical"}), None).unwrap()["snapshot"].take();
    let change = json!({"revision":read(&mut w)["revision"],"actions":actions});
    let view = w.planning(change.clone(), None).unwrap();
    w.planning(change, Some(view["token"].as_str().unwrap().into())).unwrap();
    let check = |w: &mut Workspace| {
        let before = read(w);
        let pages = w.doc.page_nums();
        let (method, reason) = if client == "agent" {
            let id = task(w);
            let result = w.ai_tool(id, "engineering_generate", &json!({"codes":["H30"],"preview":true})).unwrap().0;
            ("engineering_generate", result["items"][0]["skipped"].as_str().unwrap().to_owned())
        } else {
            ("Workspace::engineering_generate", w.engineering_generate("H30").unwrap_err())
        };
        assert!(!reason.is_empty());
        assert_eq!(pages, w.doc.page_nums());
        assert_eq!(before, read(w));
        assert!(before["readiness"]["questions"].as_array().unwrap().iter().any(|q| q["key"] == "power"));
        json!({"method":method,"blocked":reason,"revision":before["revision"],"unrated":before["items"]["P"]["fields"].get("power").is_none()})
    };
    let first = check(&mut w);
    assert_eq!(input_graph, super::physical::observe(&w, "heating"));
    assert_eq!(input_graph, super::physical::observe(&w, "heating"));
    w.save().unwrap();
    assert_eq!(input_graph, super::physical::observe(&w, "heating"));
    let saved = check(&mut w);
    let path = w.doc.project_path().unwrap().clone();
    drop(w);
    let mut w = Workspace::open(&path);
    let reopened = check(&mut w);
    assert_eq!(first, saved);
    assert_eq!(saved, reopened);
    json!({"handoff":super::handoff::check(w,"heating",input_graph),"request":{"method":first["method"],"code":"H30","power":null},"first":first,"repaired":first,"saved":saved,"reopened":reopened})
}

pub(super) fn replay(format: &str, client: &str, variant: &str) -> Value {
    let (_p, mut w, _firm) = pump_copy("rated-matrix", true, format == "linked");
    if format == "native" {
        let made = w.project_create();
        assert!(made.ok, "{}", made.message);
    }
    assert_eq!(w.doc.project.is_some(), format == "native");
    let input_graph = super::handoff::prepare(&mut w, "heating");
    if variant == "partial" {
        return missing(w, client, input_graph);
    }
    w.doc.engineering_plant_make(&new_plant("H31", "bus")).unwrap();
    let first = w.engineering_generate("H30").unwrap();
    let kit = first.drawn.iter().find(|p| p.origin.part != "field").unwrap_or_else(|| panic!("{first:?}"));
    let model = w.doc.model(kit.sheet).unwrap();
    let protection = model.devices.iter().find(|d| d.article == "F1").unwrap();
    let (device, ids) = (protection.id, protection.members.clone());
    let observe = |w: &Workspace| {
        let model = w.doc.model(kit.sheet).unwrap();
        let d = model.devices.iter().find(|d| d.id == device).unwrap();
        json!({"article":d.article,"at":d.at,"sheet":kit.sheet,"id":device.as_u32()})
    };
    crate::projekt::apply_edit(&mut w, kit.sheet, |sheet| kxmodel::edit::Edit::Move { sheet, ids, by: [0., 10.], wires: kxmodel::edit::Wires::Follow });
    let manual = observe(&w);
    assert_eq!(input_graph, super::physical::observe(&w, "heating"));
    assert_ne!(manual["at"], json!(protection.at));
    w.doc.engineering_cells_set(vec![CellIn { object: kit.origin.aggregate, key: "params".into(), text: "power_kw=2".into() }]).unwrap();
    let mut method = "Workspace::engineering_regenerate";
    if client == "agent" {
        method = "engineering_generate";
        let id = task(&mut w);
        w.ai_tool(id, "engineering_generate", &json!({"codes":["H30"]})).unwrap();
        assert_eq!(observe(&w)["article"], "F2");
        w.discard_proposal().unwrap();
        assert_eq!(observe(&w), manual);
    }
    w.engineering_regenerate("H30").unwrap();
    let revised = observe(&w);
    assert_eq!(revised["article"], "F2");
    assert_eq!(revised["at"], manual["at"]);
    let bus = task(&mut w);
    w.ai_tool(bus, "engineering_generate", &json!({"codes":["H31"]})).unwrap();
    let findings = w.gate_state().unwrap_err();
    for key in ["Bussegment", "Busadresse"] {
        assert!(findings.iter().any(|f| f.contains(key)));
    }
    w.discard_proposal().unwrap();
    assert_eq!(input_graph, super::physical::observe(&w, "heating"));
    w.save().unwrap();
    assert_eq!(input_graph, super::physical::observe(&w, "heating"));
    let saved = observe(&w);
    let path = w.doc.project_path().unwrap().clone();
    drop(w);
    let mut w = Workspace::open(&path);
    let reopened = observe(&w);
    assert_eq!(revised, saved);
    assert_eq!(saved, reopened);
    let repeat = w.engineering_regenerate("H30").unwrap();
    assert!(repeat.drawn.is_empty() && repeat.sheets.is_empty());
    json!({"handoff":super::handoff::check(w,"heating",input_graph),"request":{"method":method,"code":"H30","power":2},"first":manual,"repaired":revised,"reviewed":revised,"saved":saved,"reopened":reopened,"bus":findings})
}

pub(super) fn consistent(key: &str, v: &Value) -> bool {
    let first = &v["first"];
    let saved = &v["saved"];
    if key.contains("/partial/") {
        return first == saved && first["unrated"] == true && first["revision"].is_string() && first["blocked"].as_str().is_some_and(|s| !s.is_empty());
    }
    first["article"] == "F1"
        && saved["article"] == "F2"
        && saved == &v["reviewed"]
        && first["at"].is_array()
        && first["at"] == saved["at"]
        && first["id"].is_number()
        && first["id"] == saved["id"]
        && first["sheet"].is_number()
        && first["sheet"] == saved["sheet"]
        && v["bus"].as_array().is_some_and(|issues| ["Bussegment", "Busadresse"].iter().all(|field| issues.iter().any(|issue| issue.as_str().is_some_and(|s| s.contains(field)))))
}

#[test]
fn generated_handoff_preserves_ids_and_refuses_collisions_before_write() {
    let _settings = kxcore::settings::SettingsHere::enter();
    for mode in ["create", "join", "collision"] {
        let (_p, mut w, _firm) = pump_copy("handoff", true, false);
        let path = w.doc.project_path().unwrap().clone();
        let own = w.doc.kloxy.as_ref().unwrap().own_objects().to_owned();
        let model = kxproject::Project::from_text(&own).unwrap();
        assert!(!model.objects().aggregates.is_empty());
        let file = path.with_extension("kxp");
        if mode == "create" {
            let result = w.project_create();
            assert!(result.ok, "{}", result.message);
        } else {
            let mut target = kxproject::Project::new();
            if mode == "collision" {
                target.apply(&kxproject::Edit::Add(kxproject::Object::Plant(kxproject::Plant { code: "Other".into(), ..Default::default() }))).unwrap();
            }
            target.save(&file).unwrap();
            let bytes = std::fs::read(&file).unwrap();
            let result = w.project_add_to(&file);
            if mode == "collision" {
                assert!(!result.ok);
                assert!(w.doc.project.is_none());
                assert_eq!(w.doc.kloxy.as_ref().unwrap().own_objects(), own);
                assert_eq!(std::fs::read(&file).unwrap(), bytes);
                continue;
            }
            assert!(result.ok, "{}", result.message);
        }
        let check = |w: &Workspace| {
            let linked = &w.doc.project.as_ref().unwrap().project;
            assert_eq!(linked.objects().aggregates, model.objects().aggregates);
            assert_eq!(linked.objects().data_points, model.objects().data_points);
            assert!(w.doc.kloxy.as_ref().unwrap().own_objects().is_empty());
        };
        check(&w);
        assert!(w.undo());
        assert!(w.doc.project.is_none());
        assert_eq!(w.doc.kloxy.as_ref().unwrap().own_objects(), own);
        assert!(w.redo());
        check(&w);
        w.save().unwrap();
        drop(w);
        let reopened = Workspace::open(&path);
        check(&reopened);
    }
}
