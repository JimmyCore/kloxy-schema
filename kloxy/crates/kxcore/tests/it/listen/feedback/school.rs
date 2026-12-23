//! Exercise the public school schedule through both planning entry points.
use kxcore::Workspace;
use serde_json::{json, Value};

fn snapshot(w: &mut Workspace) -> Value {
    w.planning(json!({"revision":"","actions":[]}), None).unwrap()["snapshot"].take()
}

fn apply(w: &mut Workspace, actions: Vec<Value>) -> Result<Value, String> {
    let input = json!({"revision":snapshot(w)["revision"],"actions":actions});
    let view = w.planning(input.clone(), None)?;
    w.planning(input, Some(view["token"].as_str().unwrap().to_owned()))?;
    Ok(view["snapshot"].clone())
}

fn schedule(w: &mut Workspace, client: &str, count: usize) -> Value {
    let mut rows = vec![json!({"id":"K","kind":"room_type","name":"Klasse","quantity":24,"key":"cooling","value":true})];
    for n in 1..=count {
        let id = format!("R{n:02}");
        let mut row = json!({"id":id,"name":id,"parent":"K","kind":"room"});
        if n == 7 {
            row["key"] = json!("cooling");
            row["value"] = json!(false);
        }
        rows.push(row);
    }
    let mut actions = Vec::new();
    for (i, row) in rows.iter_mut().enumerate() {
        let source = json!({"document":"Schule","version":"1","location":i.to_string(),"author":"Test"});
        let mut add = json!({"op":"add","source":source});
        for key in ["id", "name", "kind", "parent", "quantity"] {
            add[key] = row[key].clone();
        }
        actions.push(add);
        if let Some(value) = row.get("value") {
            actions.push(json!({"op":"set","id":row["id"],"key":"cooling","status":"proposed","reason":"","evidence":{"source":source,"value":value}}));
        }
        row.as_object_mut().unwrap().extend(source.as_object().unwrap().clone());
        row["input"] = json!("room_schedule");
    }
    let initial = snapshot(w);
    if client == "agent" {
        let task = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == task).unwrap().ctx_page = 102;
        let mut input = json!({"rows":rows,"revision":initial["revision"]});
        let preview = w.ai_tool(task, "engineering_planning", &input).unwrap().0;
        assert_eq!(preview["total"], count + 1);
        assert_eq!(snapshot(w), initial);
        input["token"] = preview["token"].clone();
        w.ai_tool(task, "engineering_planning", &input).unwrap();
        assert!(w.proposal_open());
        w.accept_proposal().unwrap();
    } else {
        let predicted = apply(w, actions).unwrap();
        assert_eq!(predicted["items"], snapshot(w)["items"]);
    }
    let shown = snapshot(w);
    assert_eq!(shown["items"].as_object().unwrap().len(), count + 1);
    assert_eq!(shown["items"]["R07"]["fields"]["cooling"]["selected"]["value"], false);
    shown
}

fn school_ifc(count: usize, renumber: bool) -> String {
    let sample = include_str!("../../../../../kxproject/tests/it/project/mehrzweckhalle.ifc");
    let mut text = sample.split_once("#70=").expect("IFC fixture header").0.to_owned();
    for line in sample.lines().filter(|l| ["#10=", "#11=", "#12=", "#20=", "#50=", "#51="].iter().any(|prefix| l.starts_with(prefix))) {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("#52=IFCRELAGGREGATES('0Rel0000000000000000003',$,$,$,#12,(#20));\n");
    let mut ids = Vec::new();
    for n in 1..=count {
        let id = format!("#{}", 100 + n);
        let number = if renumber && n == 7 { 77 } else { n };
        text.push_str(&format!("{id}=IFCSPACE('0Room{n:017}',$,'R{number:02}',$,'Schule',$,$,'Klasse',.ELEMENT.,.INTERNAL.,$);\n"));
        ids.push(id);
    }
    text.push_str(&format!("#53=IFCRELAGGREGATES('0Rel0000000000000000004',$,$,$,#20,({}));\nENDSEC;\nEND-ISO-10303-21;\n", ids.join(",")));
    text
}

fn replay(format: &str, client: &str, variant: &str) -> Value {
    let p = kxtest::Projekt::mehrzweckhalle("school-matrix");
    let _company = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let path = if format == "linked" {
        p.path().to_owned()
    } else {
        let file = p.dir().join("school.kxs");
        kxadapter::ewf::convert_project(p.path(), &file).unwrap();
        file
    };
    let mut w = Workspace::open(&path);
    if format != "standalone" {
        let created = w.project_create();
        assert!(created.ok, "{}", created.message);
    }
    let count = if variant == "partial" { 20 } else { 24 };
    let first = schedule(&mut w, client, count);
    let file = p.dir().join("school.ifc");
    let import = |w: &mut Workspace, renumber| {
        std::fs::write(&file, school_ifc(count, renumber)).unwrap();
        let result = w.project_import_ifc(&file);
        assert!(result.ok, "{}", result.message);
    };
    if format == "standalone" {
        std::fs::write(&file, school_ifc(count, false)).unwrap();
        assert!(!w.project_import_ifc(&file).ok);
        assert_eq!(snapshot(&mut w), first);
        w.save().unwrap();
        drop(w);
        w = Workspace::open(&path);
        assert!(w.doc.project.is_none());
        assert_eq!(snapshot(&mut w)["items"], first["items"]);
        let created = w.project_create();
        assert!(created.ok, "{}", created.message);
        assert_eq!(snapshot(&mut w)["items"], first["items"]);
    }
    import(&mut w, false);
    let bind = |n: usize, guid: usize| json!({"op":"match","id":format!("R{n:02}"),"guid":format!("0Room{guid:017}")});
    let before = snapshot(&mut w);
    if variant == "conflict" {
        assert!(apply(&mut w, vec![bind(1, 1), bind(2, 1)]).is_err());
        assert_eq!(snapshot(&mut w), before);
    }
    let confirm = |id: &str| json!({"op":"review","id":id,"key":"cooling","choice":{"accept":0}});
    let mut initial = vec![confirm("K"), confirm("R07")];
    initial.extend((1..=20).map(|n| bind(n, n)));
    let partial = apply(&mut w, initial).unwrap();
    assert_eq!(partial["counts"]["K"]["remaining"], 4);
    let reviewed = if count == 20 { partial } else { apply(&mut w, (21..=count).map(|n| bind(n, n)).collect()).unwrap() };
    assert_eq!(reviewed["counts"]["K"]["assigned"], count);
    assert_eq!(reviewed["counts"]["K"]["remaining"], 24 - count);
    if variant == "unseen" {
        import(&mut w, true);
        assert!(w.project_structure().spaces.iter().any(|s| s.code == "R77"));
        assert_eq!(snapshot(&mut w)["items"], reviewed["items"]);
    }
    w.save().unwrap();
    let saved = snapshot(&mut w);
    drop(w);
    let mut reopened = Workspace::open(&path);
    assert!(reopened.doc.project.is_some());
    assert_eq!(reopened.doc.twin.is_some(), format == "linked");
    let cold = snapshot(&mut reopened);
    assert_eq!(cold, saved);
    let profile = json!({"source":{"document":"CH","version":"1","author":"Test","location":"1"},"reviewed_by":"Test","equipment":{"valve":1},"points":1});
    let study = json!({"kind":"rooms","data":{"room_type":"K","service":"cooling","individual":profile,"shared":profile}});
    let result = reopened.planning(json!({"study":study}), None).unwrap();
    let comparison = &result["study"];
    assert_eq!(comparison["assigned"], count);
    assert_eq!(comparison["excluded"], json!(["R07"]));
    assert_eq!(comparison["individual"]["groups"], count - 1);
    assert_eq!(comparison["rooms"].as_array().unwrap().len(), count - 1);
    assert!(comparison["shared"].is_null());
    let digest = |v: &Value| kxdocs::versions::digest(&serde_json::to_vec(v).unwrap());
    json!({"first":digest(&first),"reviewed":digest(&reviewed),"saved":digest(&saved),"reopened":digest(&cold),"counts":cold["counts"]["K"],"cooling":comparison["rooms"],"excluded":comparison["excluded"],"handoff":format=="standalone"})
}

fn binding(key: &str, candidate: &str, result: &Value) -> String {
    kxdocs::versions::digest(&serde_json::to_vec(&json!([key, candidate, result])).unwrap())
}

pub(super) fn collect(candidate: &str) -> Value {
    let _settings = kxcore::settings::SettingsHere::enter();
    let mut rows = json!({});
    for key in super::super::reference_jobs::required_cases().into_iter().filter(|k| k.starts_with("rooms/")) {
        let parts = key.split('/').collect::<Vec<_>>();
        let [_, variant, format, client] = parts.as_slice() else { panic!("invalid matrix key") };
        let result = replay(format, client, variant);
        rows[&key] = json!({"candidate":candidate,"case":key,"scope":"roomSchedule","observation":result,"binding":binding(&key,candidate,&result)});
    }
    rows
}

pub(super) fn consistent(rows: &Value, pending: &Value, candidate: &str) -> bool {
    let Some(observed) = rows.as_object() else { return false };
    let required = super::super::reference_jobs::required_cases();
    let remaining = required.iter().filter(|key| !key.starts_with("rooms/")).collect::<Vec<_>>();
    if *pending != json!(remaining) || observed.len() != 24 || required.len() != remaining.len() + observed.len() {
        return false;
    }
    observed.iter().all(|(key, row)| {
        if !key.starts_with("rooms/") || !required.contains(key) || row["candidate"] != candidate || row["case"] != *key || row["scope"] != "roomSchedule" {
            return false;
        }
        let v = &row["observation"];
        let n = if key.contains("/partial/") { 20 } else { 24 };
        let cooled = (1..=n).filter(|&i| i != 7).map(|i| format!("R{i:02}")).collect::<Vec<_>>();
        row["binding"] == binding(key, candidate, v)
            && v["counts"] == json!({"planned":24,"assigned":n,"remaining":24-n,"excess":0})
            && v["handoff"] == key.contains("/standalone/")
            && v["cooling"] == json!(cooled)
            && v["excluded"] == json!(["R07"])
            && v["first"] != v["reviewed"]
            && v["saved"] == v["reopened"]
            && ["first", "reviewed", "saved"].iter().all(|k| v[*k].as_str().is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())))
    })
}
