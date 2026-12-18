//! Focused questions of the agent on the sample: a plant, a point, a connection. Each answer names the sheets it read
//! in its revision; a question reads only the sheets its answer passes through.

use super::both::on_kloxy_sample;
use kxcore::Workspace;
use serde_json::Value;
use std::collections::BTreeSet;

fn ask(w: &mut Workspace, tool: &str, input: Value) -> Value {
    let t = w.ai_new_task(1).expect("drafter");
    w.ai_tool(t, tool, &input).unwrap_or_else(|e| panic!("{tool}: {e}")).0
}

/// The sheet numbers an answer read, from the sheet ids of its revision.
fn read(w: &Workspace, a: &Value) -> BTreeSet<i64> {
    let by_id: Vec<(u64, i64)> = w.doc.page_nums().into_iter().filter_map(|n| Some((u64::from(w.doc.sheet_id(n)?.as_u32()), n))).collect();
    a["revision"]["sheets"].as_array().unwrap().iter().map(|s| by_id.iter().find(|(id, _)| Some(*id) == s[0].as_u64()).expect("a sheet of the project").1).collect()
}

fn dev(w: &Workspace, tag: &str) -> String {
    format!("dev:{}", w.doc.devices().by_tag(tag).unwrap_or_else(|| panic!("{tag} in the sample")).id)
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

#[test]
fn a_point_is_found_with_its_device_its_path_and_its_missing_end_from_two_sheets() {
    on_kloxy_sample("query-point", |mut w| {
        // the outside air temperature of the ventilation, by its point key
        let a = ask(&mut w, "find_point", serde_json::json!({ "tag": "L01.TF02" }));
        let item = &a["items"][0];
        assert_eq!(item["device"], dev(&w, "104R2"), "{a}");
        // the sensor itself on the field device sheet, and its view in the principle diagram
        let exact = kxagents::query::bound_point(&w.doc, "L01.TF02.A01").unwrap();
        assert_eq!(exact.items[0].connections.len(), 3);
        assert!(kxagents::query::bound_point(&w.doc, "L01.TF0.A01").is_err());
        assert!(kxagents::query::bound_point(&w.doc, "H99.TF02.A01").is_err());
        let shown: Vec<(i64, &str)> = item["shown"].as_array().unwrap().iter().map(|s| (s["page"].as_i64().unwrap(), s["as_"].as_str().unwrap())).collect();
        assert_eq!(shown, [(104, "main"), (100, "view")]);
        // every pin runs over a core of -104W2 to a terminal of -104X2, whose wire towards the controller ends free
        let conns = item["connections"].as_array().unwrap();
        assert_eq!(conns.len(), 3, "{a}");
        let impact = ask(&mut w, "find_point", serde_json::json!({"tag":"L01.TF02","replacement_pins":[]}));
        assert_eq!(impact["affected"].as_array().unwrap().len(), 3);
        assert_eq!(impact["revision"], a["revision"]);
        for c in conns {
            let via: Vec<&str> = c["via"].as_array().unwrap().iter().chain(c["ends"].as_array().unwrap()).map(|p| p["tag"].as_str().unwrap()).collect();
            assert!(via.contains(&"-104W2") && via.contains(&"-104X2"), "{c}");
        }
        let missing: Vec<&Value> = a["open"].as_array().unwrap().iter().filter(|b| b["kind"] == "missing").collect();
        assert_eq!(missing.len(), 3, "{a}");
        assert!(missing.iter().all(|b| b["what"].as_str().unwrap().contains("-104X2") && b["at"].as_str().unwrap().starts_with("el:")), "{a}");
        assert_eq!(read(&w, &a), BTreeSet::from([100, 104]), "only the sheets of the sensor are read");
        assert!(a["revision"]["project"].is_u64() && a["revision"]["rules"].is_u64());
    });
}

#[test]
fn a_connection_follows_a_reference_to_the_sheet_it_continues_on() {
    on_kloxy_sample("query-connection", |mut w| {
        let a = ask(&mut w, "trace_connection", serde_json::json!({ "tag": "-103A2", "pin": "2" }));
        let c = &a["items"][0]["connections"][0];
        let ends: Vec<(String, String, i64)> =
            c["ends"].as_array().unwrap().iter().map(|e| (e["tag"].as_str().unwrap().to_string(), e["pin"].as_str().unwrap().to_string(), e["page"].as_i64().unwrap())).collect();
        assert!(ends.contains(&("-101T2".into(), "+".into(), 101)), "{a}");
        assert_eq!(c["pages"], serde_json::json!([103, 101]));
        assert_eq!(read(&w, &a), BTreeSet::from([101, 103]));
        // the reference that passes L+ on to no further sheet is an intended end, not a missing one
        assert!(a["open"].as_array().unwrap().iter().all(|b| b["kind"] == "intended"), "{a}");
        let t = w.ai_new_task(1).unwrap();
        let e = w.ai_tool(t, "trace_connection", &serde_json::json!({ "tag": "-103A2", "pin": "99" })).unwrap_err();
        assert!(e.contains("keinen Anschluss «99»"), "{e}");
    });
}

#[test]
fn similar_tags_are_told_apart_without_reading_a_sheet() {
    on_kloxy_sample("query-similar", |mut w| {
        // the outside air and the supply air temperature: L01.TF02 and L01.TF01, -104R2 and -104R4
        let mut both = vec![dev(&w, "104R2"), dev(&w, "104R4")];
        both.sort();
        for part in ["TF0", "104R"] {
            let a = ask(&mut w, "find_point", serde_json::json!({ "tag": part }));
            assert!(a["items"].as_array().unwrap().is_empty(), "nothing is picked: {a}");
            let mut candidates = strs(&a["ambiguous"][0]["candidates"]);
            candidates.sort();
            assert_eq!(candidates, both, "{part}");
            assert!(read(&w, &a).is_empty(), "an ambiguous name reads no sheet");
        }
        for (name, tag) in [("L01.TF01", "104R4"), ("-104R4", "104R4"), ("=L01-104R2", "104R2")] {
            let one = ask(&mut w, "find_point", serde_json::json!({ "tag": name }));
            assert_eq!(one["items"][0]["device"], dev(&w, tag), "{name}");
            assert!(one.get("ambiguous").is_none());
        }
        let t = w.ai_new_task(1).unwrap();
        let e = w.ai_tool(t, "find_point", &serde_json::json!({ "tag": "-999Z9" })).unwrap_err();
        assert!(e.contains("Kein Gerät"), "{e}");
    });
}

#[test]
fn a_plant_is_read_from_the_register_and_the_sheet_heads_alone() {
    on_kloxy_sample("query-plant", |mut w| {
        let a = ask(&mut w, "find_plant", serde_json::json!({ "code": "=L01" }));
        let p = &a["items"][0];
        assert_eq!(p["pages"], serde_json::json!([100, 101, 102, 103, 104, 105]));
        let tags: Vec<&str> = p["devices"].as_array().unwrap().iter().map(|d| d["tag"].as_str().unwrap()).collect();
        assert!(tags.contains(&"-104R2") && tags.contains(&"-104W2") && tags.contains(&"-103A2"), "{tags:?}");
        assert!(read(&w, &a).is_empty());
        let t = w.ai_new_task(1).unwrap();
        let e = w.ai_tool(t, "find_plant", &serde_json::json!({ "code": "H99" })).unwrap_err();
        assert!(e.contains("=H99"), "{e}");
    });
}

#[test]
fn a_plant_code_used_in_two_schematics_is_the_open_schematics_own() {
    // plant codes unique per schematic: both schematics have their own =L01
    let (_p, second, file) = crate::projekt::solution::two_schematics_where("query-plant-scope", "schema");
    let project = kxproject::Project::read(&file).unwrap();
    assert_eq!(project.objects().plants.iter().filter(|(_, p)| p.code == "L01").count(), 2);
    let mut w = Workspace::open(&second);
    w.ai.agents = kxagents::agents::Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    let own = project.plant_of("L01", Some(w.doc.project.as_ref().unwrap().schematic)).expect("its own =L01");
    let a = ask(&mut w, "find_plant", serde_json::json!({ "code": "L01" }));
    assert!(a["ambiguous"].as_array().is_none_or(|x| x.is_empty()), "{a}");
    assert_eq!(a["items"][0]["plant"], kxagents::answer::Ref::Object(own.into()).to_string());
    let aggregates: BTreeSet<String> = project.objects().aggregates.iter().filter(|(_, x)| x.plant == own).map(|(id, _)| kxagents::answer::Ref::Object(id.into()).to_string()).collect();
    let answered: BTreeSet<String> = a["items"][0]["aggregates"].as_array().unwrap().iter().map(|x| x["at"].as_str().unwrap().to_string()).collect();
    assert_eq!(answered, aggregates, "the aggregates of its own plant");
    // the context names the plant
    let t = w.ai_new_task(1).unwrap();
    let c = w.ai_message_context(t, 102).unwrap();
    assert!(c.contains("=L01"), "{c}");
}
